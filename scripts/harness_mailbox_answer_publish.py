"""Original once answer DATA publication; no lifecycle, receipt or usage proof."""
import selectors
import threading
import time
from dataclasses import fields

from harness_data_control import FixedDataControl
from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_answer_wire import answer_frames
from harness_mailbox_execution import MailboxVmResult
from harness_mailbox_call_wire import MailboxCallData
from harness_mailbox_producer_response import _check as _check_response_current
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup
from harness_worker_control import write_channel_fd
import harness_private_store as store


class _Answer:
    def __init__(self):
        self.lock, self.finish_lock = threading.RLock(), threading.Lock()
        self.active = threading.current_thread()
        self.body_ended = self.retired = self.published = False
        self.channel = self.context = self.result = self.labels = None
        self.bytes_sent = 0
        self.errors = []

    def causes(self):
        with self.lock:
            return tuple(self.errors)


class MailboxAnswerPending(RuntimeError):
    """Keep original publisher, source scopes and startup through logical exit."""
    def __init__(self, owner):
        super().__init__('original mailbox answer publication cleanup remains owned')
        self.owner, self.startup = owner, owner._startup

    @property
    def causes(self):
        return self.owner.private_causes

    def finish_cleanup(self):
        self.owner.finish_cleanup()


def _alias(startup, record):
    if (type(startup) is not MailboxStartup or type(record) is not _Answer
            or startup._sources is None or startup._sources.answer is not record):
        raise store.Refused('actual retained original mailbox answer required')
    owner = object.__new__(MailboxAnswerPublication)
    object.__setattr__(owner, '_startup', startup)
    object.__setattr__(owner, '_record', record)
    return owner


def _remember(owner, error):
    state, record = owner._startup._sources, owner._record
    with state.lock:
        if state.primary is None:
            state.primary = error
        state.stop.set()
    with record.lock:
        for actual in (state.primary, error):
            if not any(prior is actual for prior in record.errors):
                record.errors.append(actual)


def _labels(call):
    data = call.data
    if type(data) is not MailboxCallData:
        raise store.Refused('same original typed answer Call required')
    return tuple((type(value), value) for value in
                 (getattr(data, field.name) for field in fields(MailboxCallData)))


def _check(owner, *, full=True):
    root, record = owner._startup, owner._record
    source = MailboxProfileSources._alias(root, root._sources)
    if full:
        source.check_preparation()
    else:
        if record.context is None or record.labels is None:
            raise store.Refused('original full answer binding required before native IO')
        source._state.guard()
    flow, job = source.retained_first_call(), source.retained_execution_job()
    if (flow is None or job is None or not flow.completed or not flow.retired
            or flow._record.active is not None or flow.private_causes or job.private_causes
            or not job.joined or not job.retired or source._state.execution_active is not None):
        raise store.Refused('actual completed original Call flow and joined VM required')
    calls, result = flow.calls, flow.result
    if (not calls or len(calls) != len(source._state.producers) or flow.call is not calls[0]
            or type(result) is not MailboxVmResult
            or result is not source.execution_result or result is not job.result):
        raise store.Refused('same actual original Calls and VM result required')
    last = calls[-1]
    # A flat tuple pins actual objects and the complete count across writes;
    # freshly allocated nested tuples would not be the retained owners.
    context = [flow._record, job._job, last]
    for call in calls:
        if full:
            call.check_preparation()
        else:
            # Original files/bytes, exports/pins, profiles, slot and first cut.
            # Full semantic decoding stays at the stream boundaries.
            _check_response_current(call, source._state, call._deadline, full=False)
        reply, delivery = call.retained_response(), call.response_delivery
        if reply is None or delivery is None:
            raise store.Refused('actual original delivered private responses required')
        delivery.require_original(call, reply)
        context.extend((call, reply, delivery))
    context = (*context, result)
    labels = tuple(_labels(call) for call in calls)
    if record.labels is not None and labels != record.labels:
        raise store.Refused('same original ordered answer Call labels required')
    if record.context is not None and (len(context) != len(record.context)
            or any(a is not b for a, b in zip(context, record.context, strict=True))):
        raise store.Refused('same retained original answer observations required')
    with root._lock:
        root._guard()
        parent = root._parent
        if (root._sources.answer is not record or root._publishing is not record
                or record.channel is not root._control or root._root._control is not record.channel
                or type(record.channel) is not FixedDataControl
                or parent is None or root._receiving is not parent
                or not parent.ready or not parent.native_attempted or parent.retired
                or parent.stop.is_set() or parent.exited.is_set()):
            raise store.Refused('original sole parent reader and answer publisher required')
        record.channel.check()
        root._guard()
    if full:
        source.check_preparation()
    else:
        source._state.guard()
    if record.labels is None:
        record.labels = labels  # Pin every typed label before the first native write.
    return context


def _require_retired(state):
    with state.answer.lock:
        if not state.answer.retired:
            raise MailboxAnswerPending(_alias(state.startup(), state.answer))


def _release(owner):
    root, record = owner._startup, owner._record
    if not record.finish_lock.acquire(blocking=False):
        raise MailboxAnswerPending(owner)
    try:
        with record.lock:
            if not record.body_ended:
                raise MailboxAnswerPending(owner)
        with root._lock:
            if root._publishing is record:
                object.__setattr__(root, '_publishing', False)
        with record.lock:
            record.active = None
            record.retired = True
    except MailboxAnswerPending:
        raise
    except BaseException as error:
        _remember(owner, error)
        raise MailboxAnswerPending(owner) from error
    finally:
        record.finish_lock.release()


class MailboxAnswerPublication(_PrivateOwner):
    """Historical actual send DATA; no receiver, completion or refund proof."""
    __slots__ = ('_startup', '_record')

    def __init__(self):
        raise TypeError('actual original source answer publication required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox answer publication cannot be extended')

    @property
    def private_causes(self):
        return self._record.causes()

    @property
    def result(self):
        return self._record.result

    @property
    def published(self):
        with self._record.lock:
            return self._record.published

    @property
    def retired(self):
        with self._record.lock:
            return self._record.retired

    @property
    def bytes_sent(self):
        with self._record.lock:
            return self._record.bytes_sent

    def is_same_publication(self, other):
        return (type(other) is MailboxAnswerPublication and self._startup is other._startup
                and self._record is other._record)

    def finish_cleanup(self):
        """Stop admission and release only an ended original publisher token."""
        self._startup._sources.stop.set()
        _release(self)

    def __repr__(self):
        return '<MailboxAnswerPublication original send DATA; no receipt or usage>'


def _publish(source):
    if type(source) is not MailboxProfileSources:
        raise store.Refused('actual original mailbox source required')
    state, root = source._state, source._startup
    record = _Answer()
    with state.lock:
        if state.answer is not None:
            raise store.Refused('original mailbox answer publication already claimed')
        state.answer = record  # Before guards/serialization/waits/any answer bytes.
    owner = _alias(root, record)
    try:
        with root._lock:
            if root._publishing:
                raise store.Refused('original mailbox publisher already active')
            object.__setattr__(root, '_publishing', record)
            record.channel = root._control
        record.context = _check(owner)
        record.result = record.context[-1]
        call = record.context[2]
        frames = answer_frames(call.data.scope_id, call.data.sequence, record.result.answer_data())
        with selectors.DefaultSelector() as selector:
            selector.register(write_channel_fd(record.channel), selectors.EVENT_WRITE)
            for frame in frames:
                remaining = memoryview(frame)
                while remaining:
                    _check(owner, full=False)
                    if not selector.select(min(.02, max(0, root.deadline-time.monotonic()))):
                        continue
                    _check(owner, full=False)
                    if state.signal.is_set() or time.monotonic() >= root.deadline:
                        raise store.Refused('original mailbox answer cut or cancellation')
                    try:
                        count = record.channel.send(remaining)
                    except (BlockingIOError, InterruptedError):
                        continue
                    if count <= 0:
                        raise store.Refused('original mailbox answer publisher closed')
                    with record.lock:
                        record.bytes_sent += count
                    remaining = remaining[count:]
        _check(owner)
        with record.lock:
            if state.signal.is_set() or time.monotonic() >= root.deadline:
                raise store.Refused('original mailbox answer completion cut or cancellation')
            record.published = True  # Full local send only; no native receipt proof.
        return owner
    except BaseException as error:
        _remember(owner, error)
        raise
    finally:
        with record.lock:
            record.body_ended = True
        _release(owner)
