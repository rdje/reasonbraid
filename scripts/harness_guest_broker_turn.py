"""Retained original granted broker thread; no VM or source-child cleanup proof."""

import errno
import os
import selectors
import signal
import socket
import threading
import time

from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_exchange import GuestCallExchange
from harness_guest_notice_parent import GuestNoticeParent
from harness_guest_reply_pipe import GuestReplyReader
from harness_serial_parent import SerialGuestParent
import harness_private_store as store
import harness_inference_broker as broker


MAX_REFUSAL_FRAMES = 16
EXHAUSTED_BODY = b'{"error":"call budget exhausted"}'
EXHAUSTED_RESPONSE = broker.response_frame(403, EXHAUSTED_BODY)
CAPACITY_BODY = b'{"error":"source capacity exhausted"}'
CAPACITY_RESPONSE = broker.response_frame(403, CAPACITY_BODY)


class _RefusalsJoined(Exception):
    """The original join stops only post-call denial I/O, never the first reply."""


class _RefusalCancellation:
    def __init__(self, turn):
        self.turn = turn

    def is_set(self):
        if self.turn._refusals_stop.is_set():
            raise _RefusalsJoined
        self.turn._inputs._reader._guard()
        return False


class GuestBrokerTurn:
    """Retain the exact exchange before publication and join before local close.

    The caller keeps this owner and original inputs through local I/O/VM
    cleanup. Actual source-owned leases remain through their producer cleanup.
    A returned thread, reply or EOF supplies no cross-process cleanup,
    Node creator/admission, usage or goal outcome evidence.
    """
    __slots__ = ('_lock', '_inputs', '_parent', '_bridge', '_thread', '_attempted',
                 '_closed', '_exchange', '_error', '_native_start_attempted',
                 '_refusals_stop', '_serial', '_exchanges')

    def __init__(self, inputs, parent, *, source_bridge=None):
        if hasattr(self, '_lock'):
            raise TypeError('guest broker turn cannot be reinitialized')
        if type(inputs) is not GuestBrokerInputs or type(parent) not in (GuestNoticeParent, SerialGuestParent):
            raise store.Refused('original broker inputs, parent and reply/source route required')
        serial = type(parent) is SerialGuestParent
        if serial:
            if source_bridge is not None or inputs._reply_reader is not None:
                raise store.Refused('original serial startup routes required')
            parent._check_inputs(inputs)
        else:
            if (inputs._serial_startup is not None or type(source_bridge) is not socket.socket
                    or type(inputs._reply_reader) is not GuestReplyReader):
                raise store.Refused('original one-call source/reply route required')
            parent._check_execution_inputs(inputs)
            left, right = os.fstat(source_bridge.fileno()), os.fstat(parent.channel.fileno())
            if os.path.samestat(left, right):
                raise store.Refused('source and parent channels must differ')
        object.__setattr__(self, '_lock', threading.RLock())
        object.__setattr__(self, '_inputs', inputs)
        object.__setattr__(self, '_parent', parent)
        object.__setattr__(self, '_bridge', source_bridge)
        object.__setattr__(self, '_serial', serial)
        object.__setattr__(self, '_exchanges', [])
        object.__setattr__(self, '_attempted', False)
        object.__setattr__(self, '_closed', False)
        object.__setattr__(self, '_exchange', None)
        object.__setattr__(self, '_error', None)
        object.__setattr__(self, '_native_start_attempted', False)
        object.__setattr__(self, '_refusals_stop', threading.Event())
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
            if self._serial:
                self._run_serial()
                return
            exchange = GuestCallExchange(self._inputs, self._parent, source_bridge=self._bridge)
            self._retain_exchange(exchange)
            exchange.receive_response()
            if exchange.reply is not None:
                self._inputs._reader.write_response(exchange.reply)
                self._refuse_remaining()
        except BaseException as error:
            self._record(error)
            # Keep the actual exchange/Call/input scopes; joining is not cleanup.
            try:
                self.stop()
            except BaseException as cleanup:
                self._record(cleanup)

    def _retain_exchange(self, exchange):
        with self._lock:
            self._exchanges.append(exchange)
            object.__setattr__(self, '_exchange', exchange)

    def _wait_request(self):
        """Observe readiness under an actual reader borrow, without consuming.

        Idle join can stop before another slot/request is claimed. Once a
        request becomes eligible, its original exchange/cut must finish or fail.
        """
        channel = self._inputs._reader
        with channel._lock:
            if channel._reader_thread is not None:
                raise store.Refused('one original serial request wait required')
            channel._reader_thread = threading.get_ident()
            try:
                with selectors.DefaultSelector() as selector:
                    channel._guard()
                    channel._check_source()
                    selector.register(channel._fd, selectors.EVENT_READ)
                    while True:
                        with self._lock:
                            if self._closed or self._refusals_stop.is_set():
                                return False
                        self._inputs.check_preparation()
                        channel._guard()
                        channel._check_source()
                        ready = selector.select(min(.05, max(0, channel._deadline-time.monotonic())))
                        with self._lock:
                            if self._closed or self._refusals_stop.is_set():
                                return False
                        channel._guard()
                        channel._check_source()
                        if ready:
                            return True
            finally:
                channel._reader_thread = None

    def _run_serial(self):
        while self._parent.next_sequence is not None:
            if not self._wait_request():
                return
            exchange = GuestCallExchange(self._inputs, self._parent)
            self._retain_exchange(exchange)  # before publication or source IO
            exchange.receive_response()
            if exchange.reply is None:
                return  # notice/error never retires or starts another source
            self._inputs._reader.write_response(exchange.reply)
            while not self._parent.source_consumed_available.is_set():
                self._inputs.check_preparation()
                self._parent._live()
                self._parent.source_consumed_available.wait(min(.05, max(
                    0, self._parent.deadline-time.monotonic())))
            self._parent.retire_success(exchange)
        self._refuse_remaining()

    def _refuse_remaining(self):
        # Original admitted calls have been delivered. Later bounded frames
        # receive only a fixed denial: no JSON validation, staging, publication,
        # source rights, Node hold, key access or provider execution is repeated.
        # join() can stop this service after the actual VM returns, including in
        # the middle of a frame; it cannot interrupt the first reply's final guard.
        channel = self._inputs._reader
        call = self._exchange.call
        if (not call._response_delivered or call._inputs is not self._inputs
                or threading.current_thread() is not self._thread):
            raise store.Refused('original delivered broker reply required')
        if self._serial and (self._parent.next_sequence is not None
                or not self._parent._retired or self._parent._retired[-1][0] is not self._exchange):
            raise store.Refused('original serial capacity retirement required')
        body = CAPACITY_BODY if self._serial else EXHAUSTED_BODY
        response = CAPACITY_RESPONSE if self._serial else EXHAUSTED_RESPONSE
        cancellation = _RefusalCancellation(self)

        def check(*, writing=False):
            cancellation.is_set()
            self._inputs.check_preparation()
            channel._check_source(writing=writing)

        try:
            for _ in range(MAX_REFUSAL_FRAMES):
                with channel._lock:
                    if channel._reader_thread is not None:
                        raise store.Refused('one original refusal read scope required')
                    channel._reader_thread = threading.get_ident()
                    try:
                        check()
                        broker.read_frame(channel._fd, channel._maximum,
                                          channel._deadline, cancellation)
                        check()
                        channel._frames += 1
                    finally:
                        channel._reader_thread = None
                with channel._write_lock:
                    if channel._writer_thread is not None:
                        raise store.Refused('one original refusal write scope required')
                    channel._writer_thread = threading.get_ident()
                    try:
                        check(writing=True)
                        if len(body) > self._inputs.offer.provider.maximum.response_bytes:
                            raise store.Refused('bounded fixed guest refusal required')
                        with selectors.DefaultSelector() as selector:
                            selector.register(channel._write_fd, selectors.EVENT_WRITE)
                            offset = 0
                            while offset < len(response):
                                check(writing=True)
                                if not selector.select(min(0.05, max(
                                        0, channel._deadline-time.monotonic()))):
                                    continue
                                check(writing=True)
                                try:
                                    size = os.write(channel._write_fd, response[offset:])
                                except (BlockingIOError, InterruptedError):
                                    continue
                                if not 0 < size <= len(response)-offset:
                                    raise store.Refused('fixed refusal write made no progress')
                                offset += size
                                check(writing=True)
                        channel._responses += 1
                    finally:
                        channel._writer_thread = None
            raise store.Refused('fixed post-call refusal frame limit')
        except _RefusalsJoined:
            return  # local service stop only; original Call/VM/source custody remains

    def stop(self):
        """Cancel work and wake I/O; preserve Call and outer physical owners."""
        self._parent.cancel.set()
        failures = []
        # Darwin can reject SHUT_RDWR after SHUT_RD without stopping writes.
        # Drain directions independently, including an already-stopped side.
        bridges = ([slot._bridge for slot in self._parent._startup._slots]
                   if self._serial else [self._bridge])
        for bridge in bridges:
            for direction in (socket.SHUT_WR, socket.SHUT_RD):
                try:
                    bridge.shutdown(direction)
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
        """Stop post-call denials and join, retaining original reply/Call/inputs.

        The VM coordinator calls this after its producer returns. The denial stop
        cannot cancel a first response still completing its final delivery guard.
        """
        if threading.current_thread() is self._thread:
            raise store.Refused('broker thread cannot join itself')
        self._refusals_stop.set()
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
            for exchange in self._exchanges:
                try:
                    exchange.close()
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
    def exchanges(self):
        with self._lock:
            return tuple(self._exchanges)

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
