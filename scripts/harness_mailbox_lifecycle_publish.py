"""Original once lifecycle snapshot publication; no completion or usage proof."""
import selectors
import threading
import time

from harness_data_control import FixedDataControl
from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_answer_publish import MailboxAnswerPending, _alias as _answer_alias
from harness_mailbox_execution import MailboxVmResult
from harness_mailbox_first_call import MailboxFirstCallPending
from harness_mailbox_lifecycle_wire import lifecycle_frame, parse_lifecycle_frame
from harness_mailbox_parent import MailboxParentPending
from harness_mailbox_producer_execution import MailboxProducerExecutionPending
from harness_mailbox_producer_inputs import _MailboxProducerPending, MailboxProducerReadPending, _position
from harness_mailbox_producer_request import MailboxProducerStagePending
from harness_mailbox_producer_call import MailboxProducerCallPending
from harness_mailbox_input_export import MailboxInputExportPending
from harness_mailbox_sources import MailboxProfileSources
from harness_mailbox_startup import MailboxStartup
from harness_mailbox_vm import MailboxVmPreparation
from harness_mailbox_vm_job import MailboxVmJobPending
from harness_worker_control import write_channel_fd
import harness_private_store as store


class _Lifecycle:
    def __init__(self):
        self.lock, self.finish_lock = threading.RLock(), threading.Lock()
        self.active = threading.current_thread()
        self.body_ended = self.retired = self.published = False
        self.channel = self.context = self.snapshot = None
        self.bytes_sent = 0
        self.errors = []

    def causes(self):
        with self.lock:
            return tuple(self.errors)


class MailboxLifecyclePending(_MailboxProducerPending):
    """Actual original publisher token/outer scopes remain owned, not success."""
    def __init__(self, owner):
        RuntimeError.__init__(self, 'original mailbox lifecycle publication cleanup remains owned')
        self.owner, self.startup = owner, owner._startup

    @property
    def causes(self):
        return self.owner.private_causes

    def finish_cleanup(self):
        self.owner.finish_cleanup()


def _alias(startup, record):
    if (type(startup) is not MailboxStartup or type(record) is not _Lifecycle
            or startup._sources is None or startup._sources.lifecycle is not record):
        raise store.Refused('actual retained original mailbox lifecycle publisher required')
    owner = object.__new__(MailboxLifecyclePublication)
    object.__setattr__(owner, '_startup', startup)
    object.__setattr__(owner, '_record', record)
    return owner


def _remember(owner, error):
    state, record = owner._startup._sources, owner._record
    pending = isinstance(error, (MailboxLifecyclePending, MailboxAnswerPending,
        MailboxFirstCallPending, MailboxVmJobPending, MailboxParentPending,
        MailboxProducerExecutionPending, _MailboxProducerPending)) and error.startup is owner._startup
    with state.lock:
        # A same-root pending marker is custody, not a second native failure.
        if state.primary is None and not pending:
            state.primary = error
        first = state.primary
        state.stop.set()
    with record.lock:
        for actual in (first, None if pending else error):
            if actual is not None and not any(prior is actual for prior in record.errors):
                record.errors.append(actual)


def _producer_owners(state):
    """Inspect all retained operations, including partial and closed owners."""
    context, last = [], None
    if state.producers:
        _position(state, state.producers[-1])  # Original bounded predecessor chain.
    elif state.producer is not None:
        raise store.Refused('same original lifecycle producer registry required')
    for producer in state.producers:
        staged = call = exported = None
        with producer._lock:
            if producer._reading:
                raise MailboxProducerReadPending(producer)
            staged = producer._staged
        if staged is not None:
            with staged._lock:
                if staged._producer is not producer:
                    raise store.Refused('same original lifecycle staged owner required')
                if staged._preparing:
                    raise MailboxProducerStagePending(staged)
                call = staged._call
            if call is not None:
                with call._lock:
                    if call._staged is not staged:
                        raise store.Refused('same original lifecycle Call owner required')
                    if call._binding or call._publishing or call._response_active or call._delivery_active:
                        raise MailboxProducerCallPending(call)
                    exported = call._input_export
                    if call._complete:
                        last = call
                if exported is not None:
                    with exported._lock:
                        if exported._call is not call:
                            raise store.Refused('same original lifecycle export owner required')
                        if exported._active:
                            raise MailboxInputExportPending(exported)
        context.extend((producer, staged, call, exported))
    return tuple(context), last


def _owners(owner):
    """Read actual retired owners only; no file reopening, work or native join."""
    root, record = owner._startup, owner._record
    source = MailboxProfileSources._alias(root, root._sources)
    state = source._state
    with state.lock:
        flow, job, answer = state.first_call, state.execution_job, state.answer
        if flow is not None:
            from harness_mailbox_first_call import _require_retired
            _require_retired(state)
        if job is not None:
            from harness_mailbox_vm_job import _require_retired
            _require_retired(state)  # May retire a proved unattempted job; never joins.
        if answer is not None:
            from harness_mailbox_answer_publish import _require_retired
            _require_retired(state)
        if state.execution_active is not None:
            raise MailboxProducerExecutionPending(source)
        actual = state.vm
        if type(actual) is not MailboxVmPreparation:
            raise store.Refused('actual original mailbox VM preparation required')
        with actual._execution_lock:
            if actual._running or actual._execution_thread is not None or not actual._execution_done.is_set():
                raise MailboxProducerExecutionPending(source)
        producers, call = _producer_owners(state)
        parent = root._parent
        if parent is not None:
            with parent.lock:
                if parent.preparing or parent.native_attempted and not parent.ready and not parent.retired:
                    raise MailboxParentPending(root.retained_parent_watch())
        if job is None:
            if state.execution_attempted or actual._used or actual.result is not None:
                raise store.Refused('original fixed VM job required for execution observations')
            thread_state = 'not_created'
        else:
            with job.lock:
                if job.native_attempted:
                    if not job.joined:
                        raise MailboxVmJobPending(source.retained_execution_job())
                    thread_state = 'joined'
                else:
                    if state.execution_attempted or actual._used:
                        raise store.Refused('proved original unattempted VM job required')
                    thread_state = 'not_attempted'
        result = actual.result
        observations = (state.execution_result, job.result if job is not None else None,
                        flow.result if flow is not None else None,
                        answer.result if answer is not None else None)
        if ((result is not None and type(result) is not MailboxVmResult)
                or any(value is not None and value is not result for value in observations)):
            raise store.Refused('same actual original VM result required')
        context = (actual, flow, job, answer, result, parent, *producers)
        if record.context is not None and (len(context) != len(record.context)
                or any(a is not b for a, b in zip(context, record.context, strict=True))):
            raise store.Refused('same original lifecycle observation owners required')
        sequence = call.data.sequence if call is not None and call._complete else None
        if sequence is not None and call.data.scope_id != root.offer.scope_id:
            raise store.Refused('same original lifecycle Call scope required')
        captured = None
        if result is not None:
            data = result.data()
            child = data['child']
            captured = {name: child[name] for name in ('child_exit', 'outcome', 'direct_child_reaped',
                'group_signals_confirmed', 'output_complete', 'final_cpu_observed')}
            captured['input_and_boot_reverified'] = data['input_and_boot_reverified']
        row = {'protocol': 5, 'kind': 'guest_mailbox_lifecycle', 'scope_id': root.offer.scope_id,
            'source_sequence': sequence, 'vm_thread': thread_state,
            'call_flow_completed': flow.completed if flow is not None else False,
            'answer_published': answer.published if answer is not None else False,
            'failure_observed': bool(source.private_causes), 'work_stopped': state.signal.is_set(),
            'capture': captured}
        return context, row


def _check(owner):
    root, record = owner._startup, owner._record
    context, row = _owners(owner)
    # Work cancellation/closed source files do not authorize anything here.
    # This borrowed transport permits only the once bounded cleanup snapshot.
    with root._lock:
        if (root._finished or root._sources.lifecycle is not record
                or root._publishing is not record or record.channel is not root._control
                or root._root._control is not record.channel or type(record.channel) is not FixedDataControl
                or not root._clock_sent or not root._ready_sent or root.execution_data is None
                or root._receiving and root._receiving is not root._parent):
            raise store.Refused('same original lifecycle transport and received Execute required')
        root._root.check()
        record.channel.check()
        if time.monotonic() >= root.deadline:
            raise store.Refused('original mailbox lifecycle cut expired')
    return context, row


def _require_retired(state):
    with state.lifecycle.lock:
        if not state.lifecycle.retired:
            raise MailboxLifecyclePending(_alias(state.startup(), state.lifecycle))


def _release(owner):
    root, record = owner._startup, owner._record
    if not record.finish_lock.acquire(blocking=False):
        raise MailboxLifecyclePending(owner)
    try:
        with record.lock:
            if not record.body_ended:
                raise MailboxLifecyclePending(owner)
        with root._lock:
            if root._publishing is record:
                object.__setattr__(root, '_publishing', False)
        with record.lock:
            record.active = None
            record.retired = True
    except MailboxLifecyclePending:
        raise
    except BaseException as error:
        _remember(owner, error)
        raise MailboxLifecyclePending(owner) from error
    finally:
        record.finish_lock.release()


class MailboxLifecyclePublication(_PrivateOwner):
    """Retained as-of snapshot/send DATA, never actual terminal or usage proof."""
    __slots__ = ('_startup', '_record')

    def __init__(self):
        raise TypeError('actual original source lifecycle publication required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox lifecycle publication cannot be extended')

    @property
    def private_causes(self):
        return self._record.causes()

    @property
    def snapshot(self):
        return self._record.snapshot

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
        return (type(other) is MailboxLifecyclePublication and self._startup is other._startup
                and self._record is other._record)

    def finish_cleanup(self):
        """Stop and release only the ended original token; no frame retry/join."""
        self._startup._sources.stop.set()
        _release(self)

    def __repr__(self):
        return '<MailboxLifecyclePublication original snapshot DATA; no terminal proof>'


def _publish(source):
    if type(source) is not MailboxProfileSources or not source.is_bound_to(source._startup):
        raise store.Refused('actual original mailbox source required')
    state, root = source._state, source._startup
    record = _Lifecycle()
    with state.lock:
        if state.lifecycle is not None:
            raise store.Refused('original mailbox lifecycle publication already claimed')
        state.lifecycle = record  # Retained before checks/serialization/native I/O.
        prior = source.private_causes
        if state.primary is None and prior:
            state.primary = prior[0]  # A prior source-close cause remains first.
        record.errors.extend(prior)
        state.stop.set()  # Terminal observation ends work admission, never renews it.
    owner = _alias(root, record)
    try:
        with root._lock:
            if root._publishing:
                if state.answer is not None and root._publishing is state.answer:
                    raise MailboxAnswerPending(_answer_alias(root, state.answer))
                raise store.Refused('original mailbox publisher already active')
            object.__setattr__(root, '_publishing', record)
            record.channel = root._control
        record.context, row = _check(owner)
        frame = lifecycle_frame(row)
        record.snapshot = parse_lifecycle_frame(root.offer.scope_id, frame)
        remaining = memoryview(frame)
        with selectors.DefaultSelector() as selector:
            selector.register(write_channel_fd(record.channel), selectors.EVENT_WRITE)
            while remaining:
                _check(owner)
                if not selector.select(min(.02, max(0, root.deadline-time.monotonic()))):
                    continue
                _check(owner)
                if time.monotonic() >= root.deadline:
                    raise store.Refused('original mailbox lifecycle cut expired')
                try:
                    count = record.channel.send(remaining)
                except (BlockingIOError, InterruptedError):
                    continue
                if count <= 0:
                    raise store.Refused('original mailbox lifecycle publisher closed')
                with record.lock:
                    record.bytes_sent += count
                remaining = remaining[count:]
        _check(owner)
        with record.lock:
            if time.monotonic() >= root.deadline:
                raise store.Refused('original mailbox lifecycle completion cut expired')
            record.published = True  # Local send DATA only, including stopped/failed work.
        return owner
    except BaseException as error:
        _remember(owner, error)
        raise
    finally:
        with record.lock:
            record.body_ended = True
        _release(owner)
