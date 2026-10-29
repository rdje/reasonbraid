"""Retained original publication/notice owner; no producer-cleanup or budget proof."""
import threading
import time
import socket
from types import MethodType

from harness_guest_broker_call import GuestBrokerCall
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_notice_parent import GuestNoticeParent
from harness_guest_input_sender import GuestInputSender
from harness_guest_reply_pipe import GuestReplyReader
from harness_control_reader import finish_flow
import harness_private_store as store


class GuestCallExchange:
    """Prepare original call custody before a caller starts one exchange.

    Retain this owner and its parent inputs through local I/O/VM cleanup.
    Both operations keep call/input resources on reply, notice or error. There is no
    context auto-close; the owning caller explicitly closes local resources.
    No Node allowance, actual provider child or execution permit is owned here.
    Transferred source leases have independent owners; local close neither
    deletes their files nor consumes their Node/process/accounting loans.
    """
    __slots__ = ('_lock', '_closed', '_attempted', '_inputs', '_parent', '_call',
                 '_source', '_notice', '_reply', '_error')

    def __init__(self, inputs, parent, *, source_bridge=None):
        from harness_serial_parent import SerialGuestParent
        if hasattr(self, '_lock'):
            raise TypeError('guest exchange cannot be reinitialized')
        if type(inputs) is not GuestBrokerInputs or type(parent) not in (GuestNoticeParent, SerialGuestParent):
            raise store.Refused('original broker inputs and parent required')
        serial = type(parent) is SerialGuestParent
        if serial != (inputs._serial_startup is not None) or serial and source_bridge is not None:
            raise store.Refused('exact original serial parent/route required')
        if source_bridge is not None and type(source_bridge) is not socket.socket:
            raise store.Refused('original source bridge required')
        callback = inputs._cancel
        if (type(callback) is not MethodType or callback.__func__ is not threading.Event.is_set
                or callback.__self__ is not parent.cancel
                or inputs._control_channel is not parent.channel
                or inputs._deadline != parent.deadline):
            raise store.Refused('exact original exchange parent binding required')
        inputs.check_preparation()
        if serial:
            parent._check_inputs(inputs)
        with parent._lock:
            if parent._call is not None or parent._stop.is_set() or parent.reason is not None:
                raise store.Refused('original unarmed exchange parent required')
            if serial and (not parent._execution_taken or parent._execution_inputs is not inputs):
                raise store.Refused('original consumed serial execution required')
            sequence = parent.next_sequence if serial else 1
            if sequence is None:
                raise store.Refused('original serial capacity exhausted')
        object.__setattr__(self, '_lock', threading.RLock())
        object.__setattr__(self, '_closed', False)
        object.__setattr__(self, '_attempted', False)
        object.__setattr__(self, '_inputs', inputs)
        object.__setattr__(self, '_parent', parent)
        object.__setattr__(self, '_notice', None)
        object.__setattr__(self, '_reply', None)
        object.__setattr__(self, '_error', None)
        object.__setattr__(self, '_source', None)
        object.__setattr__(self, '_call', None)
        # No publication before the complete owner has returned to its caller.
        try:
            call = GuestBrokerCall(inputs,sequence)
            object.__setattr__(self, '_call', call)
            if serial:
                source_bridge = call._source_slot._bridge
            if source_bridge is not None:
                object.__setattr__(self, '_source', GuestInputSender(call,source_bridge))
        except BaseException as error:
            try:
                self.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('guest exchange construction cleanup failed',
                                         [error,cleanup]) from None
            raise

    def _take_notice(self):
        notice = self._parent.take_notice(self._call)
        object.__setattr__(self, '_notice', notice)
        if self._source is not None:
            self._source.close()  # wake an unstarted receiver; keep physical owner
        return notice

    def run(self):
        """Arm/send/wait/take once; keep original custody on every failure."""
        return self._run(False)

    def receive_response(self):
        """Return original reply data or a matching non-success notice once.

        The same attempt slot covers both operations. Reply, notice and error
        remain on this owner; none permits releasing producer/Call/input custody.
        The original parent watcher stays active after a reply. Any later guest
        write must check its original Session/Event/cut again.
        """
        return self._run(True)

    def _run(self, receive):
        with self._lock:
            if self._closed or self._attempted:
                raise store.Refused('one original exchange attempt required')
            object.__setattr__(self, '_attempted', True)
            try:
                if receive and (self._source is None
                                or type(self._call._reply_reader) is not GuestReplyReader):
                    raise store.Refused('original source and typed reply route required')
                self._parent.arm_notice(self._call)
                try:
                    self._call.publish()
                    if self._source is not None:
                        self._source.publish()
                    if receive:
                        reply = self._call.receive_response()
                        # Retain actual data before any subsequent work guard:
                        # a terminal/cancellation race must not erase it.
                        object.__setattr__(self, '_reply', reply)
                        if not (self._parent.available.is_set()
                                or self._parent.reason == 'call_notice'):
                            # Keep this guard in the same notice-aware error
                            # path as publication and receipt.
                            self._inputs.check_preparation()
                except (store.Refused,OSError) as error:
                    object.__setattr__(self, '_error', error)
                    # The exact parent may have accepted a terminal notice as
                    # the sender's final work guard observes its cancellation.
                    if self._parent.reason == 'call_notice':
                        return self._take_notice()
                    raise
                while True:
                    # The watcher sets notice/cancellation under this lock.
                    # Observe one state, rather than missing a notice between
                    # a flag check and its matching cancellation check.
                    with self._parent._lock:
                        if self._parent.available.is_set() or self._parent.reason == 'call_notice':
                            return self._take_notice()
                        if self._parent.cancel.is_set():
                            raise store.Refused('original exchange cancelled before notice')
                        if receive:
                            return self._reply
                    remaining = self._parent.deadline-time.monotonic()
                    if remaining <= 0:
                        self._parent._cancel('deadline')
                        raise store.Refused('original exchange deadline')
                    self._parent.available.wait(min(remaining,0.05))
            except BaseException as caught:
                prior = self._error
                error = (caught if prior is None or prior is caught else
                         BaseExceptionGroup('guest exchange operation failures', [prior, caught]))
                object.__setattr__(self, '_error', error)
                failures = [error]
                actions = [lambda:self._parent._cancel('exchange_failed')]
                if self._inputs._serial_startup is not None:
                    # This exchange borrows a root shared by every serial slot.
                    # Join the failed reader now, but leave physical control
                    # custody with the fixed outer main through VM cleanup.
                    actions.append(self._parent.close)
                else:
                    actions.append(lambda:finish_flow(self._parent, self._parent.channel, None))
                if self._source is not None:
                    actions.insert(0,self._source.close)
                for action in actions:
                    try:
                        action()
                    except BaseException as cleanup:
                        failures.append(cleanup)
                if len(failures) > 1:
                    grouped = BaseExceptionGroup('guest exchange stop failed',failures)
                    object.__setattr__(self, '_error', grouped)
                    raise grouped from None
                if error is not caught:
                    raise error from None
                raise

    @property
    def call(self):
        return self._call

    @property
    def notice(self):
        return self._notice

    @property
    def reply(self):
        return self._reply

    @property
    def error(self):
        return self._error

    def close(self):
        """Explicit local cleanup only; caller supplies actual lifecycle authority."""
        with self._lock:
            if not self._closed:
                object.__setattr__(self, '_closed', True)
                failures = []
                # Borrowed bridge shutdown wakes receivers. It releases no
                # physical endpoint or outer Inputs; caller owns those scopes.
                for owner in (self._source,self._call):
                    if owner is not None:
                        try:
                            owner.close()
                        except BaseException as error:
                            failures.append(error)
                if len(failures) == 1:
                    raise failures[0]
                if failures:
                    raise BaseExceptionGroup('guest exchange local cleanup failed',failures)

    def __setattr__(self, name, value):
        raise AttributeError('guest exchange is read-only')

    def __delattr__(self, name):
        raise AttributeError('guest exchange is read-only')

    def __copy__(self):
        raise TypeError('guest exchange cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('guest exchange cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('guest exchange cannot be serialized')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('guest exchange cannot be extended')

    def __repr__(self):
        return '<GuestCallExchange private original call custody>'
