"""Exact original system parent reader, grants and successful exchange retirement."""
import math
import selectors
import threading
import time
from types import MethodType

from harness_control_reader import ControlReader, only_expected
from harness_system_broker_call import SystemBrokerCall
from harness_system_broker_inputs import SystemBrokerInputs
from harness_system_input_capsule import _SystemOwner
import harness_private_store as store
from harness_serial_control import parse_execution_grant, parse_source_consumed
from harness_serial_startup import SerialStartup
from harness_worker_control import MAX_FRAME_BYTES, MAX_WAIT_SECONDS


class SystemSerialParent(_SystemOwner):
    """One actual startup/control/Event/reader, retaining its current Call.

    source_consumed data can arrive early and remain held; it advances nothing.
    The owning caller retains this parent/startup through actual input/consumer
    cleanup and joins its reader before root finish. Labels prove no Node origin,
    actual source Child/cleanup, usage or spending authority by themselves.
    """
    __slots__ = ('_startup', '_channel', '_deadline', '_capacity', '_next_sequence',
                 '_lock', '_cancel_event', '_available_event', '_stop', '_reason',
                 '_execution_inputs', '_execution_received', '_execution_taken',
                 '_execution_available', '_call', '_notice', '_taken', '_consumed',
                 '_consumed_available', '_reader', '_protocol_error', '_retired')

    def __init__(self, startup, *, deadline):
        if hasattr(self, '_startup'):
            raise TypeError('system parent cannot be reinitialized')
        if (type(startup) is not SerialStartup or type(deadline) not in (int, float)
                or not math.isfinite(deadline) or not 0 < deadline-time.monotonic() <= 30
                or deadline > startup.startup_started+30):
            raise store.Refused('original bounded serial startup/cut required')
        channel = startup._claim_parent()
        for name,value in (('_startup', startup), ('_channel', channel), ('_deadline', deadline),
                            ('_capacity', startup.capacity), ('_next_sequence', 1),
                            ('_lock', threading.RLock()), ('_cancel_event', threading.Event()),
                            ('_available_event', threading.Event()), ('_stop', threading.Event()),
                            ('_reason', None), ('_execution_inputs', None),
                            ('_execution_received', False), ('_execution_taken', False),
                            ('_execution_available', threading.Event()), ('_call', None),
                            ('_notice', None), ('_taken', False), ('_consumed', None),
                            ('_consumed_available', threading.Event()), ('_protocol_error', None),
                            ('_retired', [])):
            object.__setattr__(self,name,value)
        reader = ControlReader(channel)
        object.__setattr__(self,'_reader',reader)  # Retain before any native thread attempt.
        reader.start(self._watch,name='reasonbraid-system-parent',stop=self._stop)

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system parent cannot be extended')

    @property
    def channel(self): return self._channel

    @property
    def deadline(self): return self._deadline

    @property
    def cancel(self): return self._cancel_event

    @property
    def available(self): return self._available_event

    @property
    def execution_available(self): return self._execution_available

    @property
    def source_consumed_available(self): return self._consumed_available

    @property
    def reason(self): return self._reason

    @property
    def next_sequence(self):
        """Next unused ordinal as data; None after actual capacity is exhausted."""
        return self._next_sequence if self._next_sequence <= self._capacity else None

    def _cancel(self, reason):
        with self._lock:
            if self._reason is None:
                object.__setattr__(self,'_reason',reason)
            self.cancel.set()

    def _live(self):
        if self._stop.is_set() or self.cancel.is_set() or self._reason is not None:
            raise store.Refused('live original system parent required')
        if time.monotonic() >= self.deadline:
            raise store.Refused('original system parent expired')
        self._startup.check()

    def _check_inputs(self, inputs):
        if type(inputs) is not SystemBrokerInputs:
            raise store.Refused('actual original system inputs required')
        callback=inputs._cancel
        if (inputs._serial_startup is not self._startup or inputs._control_channel is not self.channel
                or inputs._deadline != self.deadline or type(callback) is not MethodType
                or callback.__func__ is not threading.Event.is_set or callback.__self__ is not self.cancel):
            raise store.Refused('exact original system root/Event/cut required')
        inputs.check_preparation()

    def _check_execution_inputs(self, inputs):
        """Bind the original Session coordinator to this actual system root."""
        self._check_inputs(inputs)

    def arm_execution(self, inputs):
        try:
            self._check_inputs(inputs)
            with self._lock:
                self._live()
                if self._execution_inputs is not None or self._call is not None:
                    raise store.Refused('one original system execution arm required')
                object.__setattr__(self,'_execution_inputs',inputs)
        except BaseException:
            self._cancel('invalid_execution_state')
            raise

    def take_execution(self, inputs):
        try:
            self._check_inputs(inputs)
            with self._lock:
                self._live()
                if (inputs is not self._execution_inputs or not self._execution_received
                        or self._execution_taken):
                    raise store.Refused('one original system execution receipt required')
                object.__setattr__(self,'_execution_taken',True)
        except BaseException:
            self._cancel('invalid_execution_state')
            raise

    def arm_notice(self, call):
        try:
            if type(call) is not SystemBrokerCall:
                raise store.Refused('actual original system Call required')
            self._check_inputs(call._inputs)
            call.check_preparation()
            with self._lock:
                self._live()
                if (not self._execution_taken or call._inputs is not self._execution_inputs
                        or self._call is not None or call._source_slot is None
                        or call._sequence != self._next_sequence or not 1 <= call._sequence <= self._capacity
                        or call._publication_attempted or call._closed or call._cancel is not self.cancel):
                    raise store.Refused('one matching original system Call arm required')
                object.__setattr__(self,'_call',call)
        except BaseException:
            self._cancel('invalid_notice_state')
            raise

    def take_notice(self, call):
        """Take retained non-success data once; no resource or budget transition."""
        with self._lock:
            if call is not self._call or self._notice is None or self._taken:
                raise store.Refused('one original serial notice required')
            object.__setattr__(self,'_taken',True)
            return self._notice

    def source_consumed_for(self, call):
        """Inspect actual received labels for its exact Call, granting no advance."""
        with self._lock:
            if call is not self._call or self._consumed is None:
                raise store.Refused('matching original consumed-source data required')
            return self._consumed

    def retire_success(self, exchange):
        """Retain one exact delivered exchange plus this reader's source data.

        This closes no resource, grants no next work/Node allowance and never
        resets cancellation or the original deadline. Fresh Node gates remain.
        """
        from harness_system_exchange import SystemCallExchange
        from harness_system_broker_response import SystemCallReply
        from harness_system_broker_response import SystemResponseDelivery
        try:
            if type(exchange) is not SystemCallExchange or exchange._parent is not self:
                raise store.Refused('exact original system exchange required')
            with exchange._lock:
                self._check_inputs(exchange._inputs)
                call, reply = exchange.call, exchange.reply
                if type(call) is not SystemBrokerCall:
                    raise store.Refused('actual original system Call required')
                call.check_preparation()
                delivery = call.response_delivery
                if (exchange._closed or not exchange._attempted or exchange.notice is not None
                        or exchange.error is not None or type(reply) is not SystemCallReply
                        or type(delivery) is not SystemResponseDelivery
                        or call._closed or not call._input_export_published or not call._response_delivered
                        or exchange._inputs._reader is not delivery._channel):
                    raise store.Refused('original complete successful delivery required')
                delivery.require_original(call, reply, exchange._inputs._reader)
                with self._lock:
                    self._live()
                    if (call is not self._call or call._inputs is not self._execution_inputs
                            or not self._execution_taken or self._notice is not None
                            or self._consumed is None or call._sequence != self._next_sequence
                            or self._consumed.scope_id != call._inputs.offer.guest.scope_id
                            or self._consumed.sequence != call._sequence
                            or any(old[0] is exchange for old in self._retired)):
                        raise store.Refused('matching original source-consumed delivery required')
                    # Retain actual prior owners before any current binding changes.
                    self._retired.append((exchange,self._consumed))
                    object.__setattr__(self,'_call',None)
                    object.__setattr__(self,'_notice',None)
                    object.__setattr__(self,'_taken',False)
                    object.__setattr__(self,'_consumed',None)
                    self.available.clear()
                    self.source_consumed_available.clear()
                    object.__setattr__(self,'_next_sequence',call._sequence+1)
        except BaseException:
            self._cancel('invalid_success_state')
            raise

    def _accept(self, payload, execution_owner, call_owner):
        """Under original state lock, after exact complete frame/cut checks."""
        if execution_owner is not None:
            if (self._execution_inputs is not execution_owner or self._execution_received
                    or parse_execution_grant(payload) != execution_owner.offer.guest.scope_id):
                raise store.Refused('original system execution frame required')
            object.__setattr__(self,'_execution_received',True)
            self.execution_available.set()
            return
        if (call_owner is None or self._call is not call_owner or self._notice is not None
                or not call_owner._publication_attempted):
            raise store.Refused('original armed published system Call required')
        # Only two exact fixed kinds are eligible here. Each parser validates
        # its entire own schema; no dictionary is a cleanup/admission receipt.
        from harness_inference_broker import strict_json
        value=strict_json(payload)
        if type(value) is dict and value.get('kind')=='source_consumed':
            consumed=parse_source_consumed(payload)
            if (self._consumed is not None or consumed.scope_id != call_owner._inputs.offer.guest.scope_id
                    or consumed.sequence != call_owner._sequence):
                raise store.Refused('one matching current consumed-source frame required')
            object.__setattr__(self,'_consumed',consumed)
            self.source_consumed_available.set()
        else:
            object.__setattr__(self,'_notice',call_owner.parse_notice(payload))
            self._cancel('call_notice')
            self.available.set()

    def _watch(self):
        buffer=bytearray()
        size=frame_cut=None
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(self._reader.fileno(),selectors.EVENT_READ)
                while not self._stop.is_set() and not self.cancel.is_set():
                    now=time.monotonic()
                    if now >= self.deadline:
                        self._cancel('deadline');return
                    if frame_cut is not None and now >= frame_cut:
                        self._cancel('serial_frame_deadline');return
                    if not selector.select(.05): continue
                    with self._lock:
                        execution_owner=(self._execution_inputs if not self._execution_received else None)
                        call_owner=(self._call if execution_owner is None and self._execution_taken
                                    and self._notice is None and self._call is not None
                                    and self._call._publication_attempted else None)
                    if frame_cut is None:
                        frame_cut=min(self.deadline,time.monotonic()+MAX_WAIT_SECONDS)
                    minimum=(max(1,(4 if size is None else size+4)-len(buffer))
                             if execution_owner is not None or call_owner is not None else 1)
                    try:
                        data=self._reader.receive(minimum,MAX_FRAME_BYTES+5-len(buffer),
                            deadline=frame_cut,stop=self._stop,cancel=self.cancel)
                    except BlockingIOError: continue
                    if not data:
                        self._cancel('parent_closed');return
                    with self._lock:
                        if (self._stop.is_set() or self.cancel.is_set()
                                or (execution_owner is not None and
                                    (self._execution_inputs is not execution_owner or self._execution_received))
                                or (execution_owner is None and
                                    (call_owner is None or self._call is not call_owner or self._notice is not None))):
                            self._cancel('unexpected_input');return
                        buffer.extend(data)
                        if size is None and len(buffer)>=4:
                            size=int.from_bytes(buffer[:4],'big')
                            if not 0<size<=MAX_FRAME_BYTES:
                                self._cancel('unexpected_input');return
                        if size is not None and len(buffer)>=size+4:
                            if len(buffer)!=size+4:
                                self._cancel('unexpected_input');return
                            if time.monotonic()>=frame_cut:
                                self._cancel('serial_frame_deadline');return
                            self._accept(bytes(buffer[4:]),execution_owner,call_owner)
                            buffer.clear()
                            size=frame_cut=None
        except BaseException as error:
            if only_expected(error,'RawReadCancelled') and (self._stop.is_set() or self.cancel.is_set()): return
            if only_expected(error,'RawReadExpired'):
                self._cancel('deadline' if time.monotonic()>=self.deadline else 'serial_frame_deadline');return
            if isinstance(error,ValueError) and not any(prior is error for prior in self._reader.errors):
                object.__setattr__(self,'_protocol_error',error)
                self._cancel('invalid_serial_message');return
            self._reader.remember(error)
            self._cancel('parent_channel_error')

    def close(self):
        self._reader.close()
        self._reader.raise_errors()

    @property
    def reader_closed(self): return self._reader.closed

    @property
    def errors(self): return tuple(self._reader.errors)

    @property
    def protocol_error(self): return self._protocol_error

    def __repr__(self): return '<SystemSerialParent private original reader and bindings>'
