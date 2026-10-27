"""Sole original guest parent reader with execution and terminal notice slots."""
import math
import selectors
import threading
import time
from types import MethodType

from harness_guest_broker_call import GuestBrokerCall
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_execution_grant import parse_execution_grant
import harness_private_store as store
from harness_worker_control import MAX_FRAME_BYTES, MAX_WAIT_SECONDS, prepare_channel


class GuestNoticeParent:
    """Retain one original cancellation Event through caller-owned input cleanup.

    Starts unarmed. Original Inputs may arm one execution receipt before the
    original Call slot. No reader or deadline is replaced between those steps.
    One exact original Call may arm before publication; accepted
    non-success cancels work and can be taken once as data. No successful advance,
    resource close, usage/accounting proof, Node grant or automatic retry exists.
    The owning turn closes/joins this reader after original input cleanup.
    """
    def __init__(self, channel, *, deadline):
        if hasattr(self, '_thread'):
            raise TypeError('guest parent cannot be reinitialized')
        if (type(deadline) not in (int,float) or not math.isfinite(deadline)
                or not 0 < deadline-time.monotonic() <= 30):
            raise store.Refused('original bounded guest parent cut required')
        prepare_channel(channel)
        self._channel, self._deadline = channel, deadline
        self._cancel_event, self._available_event, self._stop = (threading.Event() for _ in range(3))
        self._lock = threading.RLock()
        self._call, self._notice = None, None
        self._execution_inputs = None
        self._execution_received = self._execution_taken = False
        self._execution_available = threading.Event()
        self._taken = False
        self._reason = None
        self._thread = threading.Thread(target=self._watch, name='reasonbraid-guest-parent')
        self._thread.start()

    @property
    def channel(self):
        return self._channel

    @property
    def deadline(self):
        return self._deadline

    @property
    def cancel(self):
        return self._cancel_event

    @property
    def available(self):
        return self._available_event

    @property
    def execution_available(self):
        return self._execution_available

    @property
    def reason(self):
        return self._reason

    def _cancel(self, reason):
        with self._lock:
            if self._reason is None:
                self._reason = reason
            self.cancel.set()

    def _check_execution_inputs(self, inputs):
        if type(inputs) is not GuestBrokerInputs:
            raise store.Refused('original guest broker inputs required')
        callback = inputs._cancel
        if (type(callback) is not MethodType or callback.__func__ is not threading.Event.is_set
                or callback.__self__ is not self.cancel
                or inputs._control_channel is not self.channel
                or inputs._deadline != self.deadline):
            raise store.Refused('exact original execution parent binding required')
        inputs.check_preparation()

    def arm_execution(self, inputs):
        """Arm once before readiness publication using exact original Inputs.

        This starts no VM or provider and creates no transferable permit.
        """
        try:
            self._check_execution_inputs(inputs)
            with self._lock:
                if (self._stop.is_set() or self.cancel.is_set() or self._reason is not None
                        or self._call is not None or self._execution_inputs is not None
                        or time.monotonic() >= self.deadline):
                    raise store.Refused('one original execution slot required')
                self._execution_inputs = inputs
        except BaseException:
            self._cancel('invalid_execution_state')
            raise

    def take_execution(self, inputs):
        """Consume the matching live receipt once, returning no copied permit.

        The later fixed coordinator must keep these same original owners and
        perform actual execution/cleanup; this is no usage or settlement fact.
        """
        try:
            self._check_execution_inputs(inputs)
            with self._lock:
                if (inputs is not self._execution_inputs or not self._execution_received
                        or self._execution_taken or self._stop.is_set()
                        or self.cancel.is_set() or time.monotonic() >= self.deadline):
                    raise store.Refused('one live original execution receipt required')
                self._execution_taken = True
        except BaseException:
            self._cancel('invalid_execution_state')
            raise

    def arm_notice(self, call):
        """Bind one exact call before bytes; copied labels cannot arm a slot."""
        try:
            if type(call) is not GuestBrokerCall:
                raise store.Refused('original guest broker call required')
            call.check_preparation()
            with self._lock:
                if (self._stop.is_set() or self.cancel.is_set() or self._reason is not None or self._call is not None
                        or time.monotonic() >= self.deadline
                        or call._publication_attempted or call._closed or call._sequence != 1
                        or call._cancel is not self.cancel
                        or call._inputs._control_channel is not self.channel
                        or call._inputs._deadline != self.deadline
                        or (self._execution_inputs is not None
                            and (call._inputs is not self._execution_inputs
                                 or not self._execution_taken))):
                    raise store.Refused('one original guest notice slot required')
                self._call = call
        except BaseException:
            self._cancel('invalid_notice_state')
            raise

    def take_notice(self, call):
        """Take matching data once, including after terminal cancellation.

        No descriptor, call allowance, cleanup or settlement state is released.
        """
        with self._lock:
            if call is not self._call or self._notice is None or self._taken:
                raise store.Refused('one original available notice required')
            self._taken = True
            return self._notice

    def _watch(self):
        buffer = bytearray()
        size, frame_cut = None, None
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(self.channel, selectors.EVENT_READ)
                while not self._stop.is_set() and not self.cancel.is_set():
                    now = time.monotonic()
                    if now >= self.deadline:
                        self._cancel('deadline'); return
                    if frame_cut is not None and now >= frame_cut:
                        self._cancel('notice_frame_deadline'); return
                    if not selector.select(0.05):
                        continue
                    try:
                        data = self.channel.recv(MAX_FRAME_BYTES+5-len(buffer))
                    except BlockingIOError:
                        continue
                    if not data:
                        self._cancel('parent_closed'); return
                    with self._lock:
                        execution = (self._execution_inputs is not None
                                     and not self._execution_received)
                        if not execution and (self._call is None or self._notice is not None):
                            self._cancel('unexpected_input'); return
                        if frame_cut is None:
                            frame_cut = min(self.deadline,time.monotonic()+MAX_WAIT_SECONDS)
                        buffer.extend(data)
                        if size is None and len(buffer) >= 4:
                            size = int.from_bytes(buffer[:4],'big')
                            if not 0 < size <= MAX_FRAME_BYTES:
                                self._cancel('unexpected_input'); return
                        if size is not None and len(buffer) >= size+4:
                            if len(buffer) != size+4:
                                self._cancel('unexpected_input'); return
                            if time.monotonic() >= frame_cut:
                                self._cancel('notice_frame_deadline'); return
                            if execution:
                                try:
                                    scope = parse_execution_grant(bytes(buffer[4:]))
                                    if scope != self._execution_inputs.offer.guest.scope_id:
                                        raise store.Refused('original execution scope required')
                                except store.Refused:
                                    self._cancel('invalid_execution_grant'); return
                                self._execution_received = True
                                buffer.clear()
                                size, frame_cut = None, None
                                self.execution_available.set()
                                continue
                            self._notice = self._call.parse_notice(bytes(buffer[4:]))
                            self._cancel('call_notice')
                            self.available.set()
                            return  # terminal non-success; no implicit retry
        except store.Refused:
            self._cancel('invalid_notice')
        except BaseException:
            self._cancel('parent_channel_error')

    def close(self):
        self._stop.set()
        self._thread.join()

    def __copy__(self):
        raise TypeError('guest parent cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('guest parent cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('guest parent cannot be serialized')

    def __repr__(self):
        return '<GuestNoticeParent private original reader and notice slot>'
