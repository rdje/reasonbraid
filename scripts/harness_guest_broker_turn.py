"""Retained original granted broker thread; no VM or source-child cleanup proof."""

import errno
import os
import signal
import socket
import threading

from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_exchange import GuestCallExchange
from harness_guest_notice_parent import GuestNoticeParent
from harness_guest_reply_pipe import GuestReplyReader
import harness_private_store as store


class GuestBrokerTurn:
    """Retain the exact exchange before publication and join before local close.

    The caller keeps this owner and original inputs through local I/O/VM
    cleanup. Actual source-owned leases remain through their producer cleanup.
    A returned thread, reply or EOF supplies no cross-process cleanup,
    Node creator/admission, usage or goal outcome evidence.
    """
    __slots__ = ('_lock', '_inputs', '_parent', '_bridge', '_thread', '_attempted',
                 '_closed', '_exchange', '_error', '_native_start_attempted')

    def __init__(self, inputs, parent, *, source_bridge):
        if hasattr(self, '_lock'):
            raise TypeError('guest broker turn cannot be reinitialized')
        if (type(inputs) is not GuestBrokerInputs or type(parent) is not GuestNoticeParent
                or type(source_bridge) is not socket.socket
                or type(inputs._reply_reader) is not GuestReplyReader):
            raise store.Refused('original broker inputs, parent and reply/source route required')
        parent._check_execution_inputs(inputs)
        left, right = os.fstat(source_bridge.fileno()), os.fstat(parent.channel.fileno())
        if os.path.samestat(left, right):
            raise store.Refused('source and parent channels must differ')
        object.__setattr__(self, '_lock', threading.RLock())
        object.__setattr__(self, '_inputs', inputs)
        object.__setattr__(self, '_parent', parent)
        object.__setattr__(self, '_bridge', source_bridge)
        object.__setattr__(self, '_attempted', False)
        object.__setattr__(self, '_closed', False)
        object.__setattr__(self, '_exchange', None)
        object.__setattr__(self, '_error', None)
        object.__setattr__(self, '_native_start_attempted', False)
        # Tracked before start: interruption after native thread creation cannot
        # lose the handle or a later exchange's cleanup obligation.
        object.__setattr__(self, '_thread', threading.Thread(
            target=self._run, name='reasonbraid-guest-broker-turn'))

    def _record(self, error):
        with self._lock:
            prior = self._error
            if prior is not error:
                object.__setattr__(self, '_error', error if prior is None else
                    BaseExceptionGroup('guest broker turn failures', [prior, error]))

    def start(self):
        """Consume the original matching execution receipt once, then start."""
        failure = None
        with self._lock:
            if self._closed or self._attempted:
                raise store.Refused('one original broker turn start required')
            object.__setattr__(self, '_attempted', True)
            try:
                self._parent.take_execution(self._inputs)  # no copied permit
                self._start_thread()
            except BaseException as error:
                failure = error
        if failure is not None:
            self._record(failure)
            failures = [failure]
            for action in (self.stop, self.join):
                try:
                    action()
                except BaseException as cleanup:
                    failures.append(cleanup)
                    self._record(cleanup)
            if len(failures) > 1:
                raise BaseExceptionGroup('guest broker startup and stop failed', failures) from None
            raise failure

    def _start_thread(self):
        # Serialize start against close, but release this lock before joining:
        # the new thread needs it to retain its exchange or failure.
        if threading.current_thread() is not threading.main_thread():
            raise store.Refused('fixed broker startup requires the main thread')
        for number in signal.valid_signals():
            handler = signal.getsignal(number)
            if (callable(handler) and (number != signal.SIGINT
                    or handler is not signal.default_int_handler)):
                raise store.Refused('fixed broker startup requires standard signal handlers')
        if signal.getsignal(signal.SIGINT) is not signal.default_int_handler:
            raise store.Refused('fixed broker startup requires standard SIGINT handling')
        # An OS mask on main alone cannot stop Python dispatch after another
        # thread receives SIGINT. Defer the standard Python handler until start
        # acknowledges the native thread; then replay cancellation and join.
        interrupted = [False]

        def defer_interrupt(_number, _frame):
            interrupted[0] = True

        failures = []
        try:
            signal.signal(signal.SIGINT, defer_interrupt)
            object.__setattr__(self, '_native_start_attempted', True)
            self._thread.start()
        except BaseException as error:
            failures.append(error)
        try:
            signal.signal(signal.SIGINT, signal.default_int_handler)
        except BaseException as error:
            failures.append(error)
        if interrupted[0]:
            try:
                signal.default_int_handler(signal.SIGINT, None)
            except BaseException as error:
                failures.append(error)
        if len(failures) == 1:
            raise failures[0]
        if failures:
            raise BaseExceptionGroup('guest broker thread startup failures', failures)

    def _run(self):
        try:
            exchange = GuestCallExchange(self._inputs, self._parent, source_bridge=self._bridge)
            with self._lock:
                object.__setattr__(self, '_exchange', exchange)
            exchange.receive_response()
            if exchange.reply is not None:
                self._inputs._reader.write_response(exchange.reply)
        except BaseException as error:
            self._record(error)
            # Keep the actual exchange/Call/input scopes; joining is not cleanup.
            try:
                self.stop()
            except BaseException as cleanup:
                self._record(cleanup)

    def stop(self):
        """Cancel work and wake I/O; preserve Call and outer physical owners."""
        self._parent.cancel.set()
        failures = []
        # Darwin can reject SHUT_RDWR after SHUT_RD without stopping writes.
        # Drain directions independently, including an already-stopped side.
        for direction in (socket.SHUT_WR, socket.SHUT_RD):
            try:
                self._bridge.shutdown(direction)
            except OSError as error:
                if error.errno not in (errno.ENOTCONN, errno.EBADF):
                    failures.append(error)
            except BaseException as error:
                failures.append(error)
        try:
            self._inputs._reader.close()
        except BaseException as error:
            failures.append(error)
        if len(failures) == 1:
            raise failures[0]
        if failures:
            raise BaseExceptionGroup('guest broker stop failures', failures)

    def join(self):
        """Join the actual thread without closing its retained Call or inputs."""
        if threading.current_thread() is self._thread:
            raise store.Refused('broker thread cannot join itself')
        with self._lock:
            started = self._thread.ident is not None
            if self._native_start_attempted and not started:
                raise store.Refused('native broker thread startup remains unconfirmed')
        if started:
            self._thread.join()

    def close(self):
        """Explicit local cleanup after joined I/O and caller-owned VM cleanup.

        Transferred source leases remain source-owned; files are not deleted.
        """
        if threading.current_thread() is self._thread:
            raise store.Refused('broker thread cannot release its caller custody')
        with self._lock:
            object.__setattr__(self, '_closed', True)  # serialize against start
        failures, joined = [], False
        try:
            self.stop()
        except BaseException as error:
            failures.append(error)
            self._record(error)
        try:
            self.join()
            joined = True
        except BaseException as error:
            failures.append(error)
            self._record(error)
        # Never release an exchange after an unconfirmed join.
        if not joined or self._thread.is_alive():
            failures.append(store.Refused('original broker join remains unconfirmed'))
            raise BaseExceptionGroup('guest broker cleanup deferred', failures) from None
        with self._lock:
            if self._exchange is not None:
                try:
                    self._exchange.close()
                except BaseException as error:
                    failures.append(error)
                    self._record(error)
        if len(failures) == 1:
            raise failures[0]
        if failures:
            raise BaseExceptionGroup('guest broker local cleanup failures', failures)

    @property
    def exchange(self):
        with self._lock:
            return self._exchange

    @property
    def error(self):
        with self._lock:
            return self._error

    def __setattr__(self, name, value):
        raise AttributeError('guest broker turn is read-only')

    def __delattr__(self, name):
        raise AttributeError('guest broker turn is read-only')

    def __copy__(self):
        raise TypeError('guest broker turn cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('guest broker turn cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('guest broker turn cannot be serialized')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('guest broker turn cannot be extended')

    def __repr__(self):
        return '<GuestBrokerTurn private original thread custody>'
