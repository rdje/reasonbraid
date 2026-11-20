"""Original Call/VM coordination; no parent reader, accounting or use grant."""
import select
import threading
import time

from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_producer_execution import _prepared_vm, MailboxProducerExecutionPending
from harness_mailbox_producer_inputs import _MailboxProducerPending
from harness_mailbox_startup import MailboxStartup, MailboxStartupCleanupPending
from harness_mailbox_vm_job import MailboxVmJobPending
import harness_private_store as store


class _FirstCall:
    def __init__(self):
        self.lock = threading.RLock()
        self.active = threading.current_thread()  # Before guards or any derived factory.
        self.retired = self.completed = False
        self.result = None
        self.errors = []

    def causes(self):
        with self.lock:
            return tuple(self.errors)


class MailboxFirstCallPending(RuntimeError):
    """Actual controller/VM cleanup remains held by this same original root."""
    def __init__(self, owner):
        super().__init__('original mailbox first-Call cleanup remains owned')
        self.owner, self.startup = owner, owner._startup

    @property
    def causes(self):
        return self.owner.private_causes

    def finish_cleanup(self):
        self.owner.finish_cleanup()


def _alias(startup, record):
    if (type(startup) is not MailboxStartup or type(record) is not _FirstCall
            or startup._sources is None or startup._sources.first_call is not record):
        raise store.Refused('actual retained original first-Call controller required')
    owner = object.__new__(MailboxFirstCall)
    for name, value in (('_startup', startup), ('_record', record)):
        object.__setattr__(owner, name, value)
    return owner


def _require_retired(state):
    with state.first_call.lock:
        if not state.first_call.retired:
            raise MailboxFirstCallPending(_alias(state.startup(), state.first_call))


def _remember(owner, error):
    state, record = owner._sources()._state, owner._record
    with state.lock:
        if state.primary is None:
            state.primary = error
        first = state.primary
        state.stop.set()
    pending_types = (MailboxFirstCallPending, MailboxVmJobPending,
                     MailboxProducerExecutionPending, _MailboxProducerPending,
                     MailboxStartupCleanupPending)

    def leaves(actual):
        if isinstance(actual, BaseExceptionGroup):
            for child in actual.exceptions:
                yield from leaves(child)
        elif (actual is first or not isinstance(actual, pending_types)
              or actual.startup is not owner._startup):
            yield actual

    with record.lock:
        # The underlying owner can have retained a VM failure before a canceled
        # request read reports it. Preserve that actual first object, not labels.
        for actual in (first, *leaves(error)):
            if not any(prior is actual for prior in record.errors):
                record.errors.append(actual)


def _join_cleanup(owner):
    record = owner._record
    job = owner._sources().retained_execution_job()
    if job is None:
        return True
    try:
        job._retire()  # Original native join only; never close outer files here.
    except MailboxVmJobPending:
        for error in job.private_causes:
            _remember(owner, error)
        return False
    finally:
        if job.result is not None:
            with record.lock:
                record.result = job.result  # Retained DATA even after refusal.
    for error in job.private_causes:
        _remember(owner, error)
    return job.retired


def _retire(owner):
    """Consume only original body/VM custody, leaving outer close to its owner."""
    with owner._record.lock:
        if owner._record.active is not None:
            raise MailboxFirstCallPending(owner)
    if not _join_cleanup(owner):
        raise MailboxFirstCallPending(owner)
    with owner._record.lock:
        owner._record.retired = True


class MailboxFirstCall(_PrivateOwner):
    """Retained actual flow observations; cannot construct or restart a Call."""
    __slots__ = ('_startup', '_record')

    def __init__(self):
        raise TypeError('actual original source first-Call invocation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('first-Call controller cannot be extended')

    def _sources(self):
        from harness_mailbox_sources import MailboxProfileSources
        state = self._startup._sources
        if state is None or state.first_call is not self._record:
            raise store.Refused('same actual original first-Call root required')
        return MailboxProfileSources._alias(self._startup, state)

    @property
    def private_causes(self):
        return self._record.causes()

    @property
    def result(self):
        with self._record.lock:
            return self._record.result

    @property
    def completed(self):
        """Local flow DATA only; no source completion, usage or next-call credit."""
        with self._record.lock:
            return self._record.completed

    @property
    def retired(self):
        """This synchronous scope ended and its native VM job was consumed."""
        with self._record.lock:
            return self._record.retired

    @property
    def call(self):
        source = self._sources()
        producer = source.retained_producer_inputs()
        request = producer.retained_request() if producer is not None else None
        return request.retained_call() if request is not None else None

    @property
    def calls(self):
        """Actual completed original bindings, including after close; no grant."""
        state = self._sources()._state
        with state.lock:
            return tuple(call for producer in state.producers
                         if (request := producer.retained_request()) is not None
                         and (call := request.retained_call()) is not None)

    def is_same_controller(self, other):
        return (type(other) is MailboxFirstCall and self._startup is other._startup
                and self._record is other._record)

    def finish_cleanup(self):
        """Stop and consume only original cleanup; do no new Call/VM work."""
        source = self._sources()
        source._state.stop.set()
        _retire(self)
        source.close()

    def __repr__(self):
        return '<MailboxFirstCall retained original flow DATA; no completion grant>'


def _next_or_join(owner, call, job):
    """Wait on the original VM FIFO; only its actual join establishes the end."""
    source = owner._sources()
    state, startup = source._state, owner._startup
    producer = call._staged._producer
    fifo = state.vm._fifos[1]

    def check():
        with state.lock:
            if (state.first_call is not owner._record
                    or owner._record.active is not threading.current_thread()
                    or state.execution_job is not job._job or job._startup is not startup
                    or state.producers[-1] is not producer or state.vm._fifos[1] is not fifo):
                raise store.Refused('actual original ordered controller/VM/request required')
            # This checks the retained reader against both the actual VM FIFO
            # and its current name, together with original files, slot and cut.
            call.check_preparation()

    while True:
        check()
        if job._job.exited.is_set():
            result = job.join()  # The event prompts a real join, never success.
            check()
            ready, _, _ = select.select([fifo[1]], [], [], 0)
            check()
            if ready:
                raise store.Refused('request bytes remain after original VM joined')
            return None, result
        ready, _, _ = select.select([fifo[1]], [], [], min(.05, max(0, call._deadline-time.monotonic())))
        check()
        if job._job.exited.is_set():
            continue  # Join and inspect the final FIFO before accepting more work.
        if ready:
            return call.prepare_next_inputs(), None


def _run(source):
    return _coordinate(source, ordered=False)


def _run_ordered(source):
    return _coordinate(source, ordered=True)


def _coordinate(source, *, ordered):
    from harness_mailbox_sources import MailboxProfileSources
    if type(source) is not MailboxProfileSources:
        raise store.Refused('actual original mailbox profile sources required')
    state, startup = source._state, source._startup
    record = _FirstCall()
    with state.lock:
        if state.first_call is not None:
            raise store.Refused('original first-Call controller already claimed')
        state.first_call = record  # Before guards, factories, native starts or bytes.
    owner = _alias(startup, record)
    try:
        _prepared_vm(source)
        if state.producer is not None or state.execution_job is not None or state.execution_attempted:
            raise store.Refused('unclaimed original first-Call producer and VM job required')
        producer = source.prepare_producer_inputs()
        job = source.prepare_execution_job()
        job.start()
        completed = []
        while True:
            producer.read_request()
            call = producer.prepare_request().prepare_call()
            call.publish()
            call.export_inputs()
            reply = call.receive_response()
            delivery = call.deliver_response()
            completed.append((call, reply, delivery))
            if not ordered:
                result = job.join()
                break
            producer, result = _next_or_join(owner, call, job)
            if producer is None:
                break
        with record.lock:
            record.result = result
        source.check_preparation()
        actual = owner.calls
        if (len(actual) != len(completed) or owner.call is not completed[0][0]
                or any(call is not row[0] for call, row in zip(actual, completed, strict=True))
                or not job.joined
                or source.execution_result is not result or job.result is not result):
            raise store.Refused('actual original delivered Call and joined VM observations required')
        for call, reply, delivery in completed:
            call.check_preparation()
            delivery.require_original(call, reply)
            if call.retained_response() is not reply or call.response_delivery is not delivery:
                raise store.Refused('same actual original ordered response/delivery required')
        source.check_preparation()
        with record.lock:
            record.completed = True
    except BaseException as error:
        _remember(owner, error)
    finally:
        try:
            retired = _join_cleanup(owner)
        except BaseException as error:
            _remember(owner, error)
            retired = False
        with record.lock:
            record.active = None
            record.retired = retired
    if not record.retired:
        raise MailboxFirstCallPending(owner)
    errors = owner.private_causes
    if len(errors) == 1:
        raise errors[0]
    if errors:
        raise BaseExceptionGroup('original mailbox first-Call flow failed', list(errors)) from None
    if not record.completed or record.result is None:
        raise store.Refused('complete original first-Call observations required')
    return record.result
