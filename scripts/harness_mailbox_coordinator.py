"""Fixed original caller/VM/parent custody and once terminal DATA; no use grant."""
import threading

from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_answer_publish import MailboxAnswerPending
from harness_mailbox_first_call import MailboxFirstCallPending, _retire as _retire_flow
from harness_mailbox_parent import MailboxParentPending
from harness_mailbox_producer_execution import MailboxProducerExecutionPending, _prepared_vm
from harness_mailbox_producer_inputs import _MailboxProducerPending
from harness_mailbox_startup import MailboxStartup, MailboxStartupCleanupPending
from harness_mailbox_vm_job import MailboxVmJobPending
import harness_private_store as store


class _Coordinator:
    def __init__(self):
        self.lock, self.finish_lock = threading.RLock(), threading.Lock()
        self.active = threading.current_thread()
        self.thread = self.closing = self.result = None
        self.native_attempted = self.caller_joined = self.caller_retired = False
        self.entered, self.exited = threading.Event(), threading.Event()
        self.retired = self.completed = False
        self.errors = []

    def causes(self):
        with self.lock:
            return tuple(self.errors)


class MailboxCoordinatorPending(RuntimeError):
    """Actual original coordinator/caller and outer scopes remain held."""
    def __init__(self, owner):
        super().__init__('original mailbox coordinator cleanup remains owned')
        self.owner, self.startup = owner, owner._startup

    @property
    def causes(self):
        return self.owner.private_causes

    def finish_cleanup(self):
        self.owner.finish_cleanup()


def _alias(root, record):
    if (type(root) is not MailboxStartup or type(record) is not _Coordinator
            or root._coordinator is not record):
        raise store.Refused('actual retained original mailbox coordinator required')
    owner = object.__new__(MailboxCoordinator)
    object.__setattr__(owner, '_startup', root)
    object.__setattr__(owner, '_record', record)
    return owner


def _require_invoker(root, *, caller=False):
    record = root._coordinator
    if record is not None:
        with record.lock:
            actual = record.thread if caller else record.active
            if actual is not threading.current_thread() or record.retired:
                raise store.Refused('original mailbox coordinator owns this operation')


def _require_retired(root):
    record = root._coordinator
    if record is not None:
        with record.lock:
            if not record.retired and record.closing is not threading.current_thread():
                raise MailboxCoordinatorPending(_alias(root, record))


def _remember(owner, error=None):
    root, record = owner._startup, owner._record
    source = root.retained_profile_sources()
    pending_types = (MailboxCoordinatorPending, MailboxFirstCallPending, MailboxVmJobPending,
                     MailboxAnswerPending, MailboxParentPending, MailboxProducerExecutionPending,
                     _MailboxProducerPending, MailboxStartupCleanupPending)

    def leaves(actual):
        if isinstance(actual, BaseExceptionGroup):
            for child in actual.exceptions:
                yield from leaves(child)
        elif isinstance(actual, pending_types) and (
                getattr(actual, 'startup', None) is root
                or isinstance(actual, MailboxStartupCleanupPending) and actual.owner is root):
            # Custody markers are not additional native failures. Their actual
            # retained causes still survive (including consumed close errors).
            yield from getattr(actual, 'causes', ())
        elif actual is not None:
            yield actual

    prior = source.private_causes if source is not None else ()
    actuals = (*prior, *leaves(error))
    if source is not None:
        with source._state.lock:
            if source._state.primary is None and actuals:
                source._state.primary = actuals[0]
            with record.lock:
                for actual in actuals:
                    if not any(earlier is actual for earlier in record.errors):
                        record.errors.append(actual)
            if error is not None:
                source._state.stop.set()  # The first cause is visible before stop.
    if error is not None:
        root.close()


def _call(owner):
    record = owner._record
    record.entered.set()
    try:
        result = owner._startup.retained_profile_sources().run_first_call()
        with record.lock:
            record.result = result
    except BaseException as error:
        _remember(owner, error)
    finally:
        record.exited.set()  # Actual caller join, not this event, retires custody.


def _join_caller(owner):
    record = owner._record
    with record.lock:
        if record.caller_retired:
            return True
        if not record.native_attempted:
            record.thread = None  # Proven no native attempt, not missing-ident inference.
            record.caller_retired = True
            return True
        thread = record.thread
        if thread is threading.current_thread() or thread.ident is None:
            return False
    try:
        thread.join()  # No source/root/record state lock spans any native join.
        if thread.is_alive():
            raise store.Refused('original mailbox caller join unconfirmed')
    except BaseException as error:
        _remember(owner, error)
        return False
    with record.lock:
        record.caller_joined = record.caller_retired = True
    if not record.exited.is_set():
        _remember(owner, store.Refused('original mailbox caller target exit not observed'))
    return True


def _drain(owner, *, answer):
    """One serialized advance; never start a caller/VM/Call or renew a cut."""
    root, record = owner._startup, owner._record
    source = root.retained_profile_sources()
    if not _join_caller(owner):
        return False
    parent = root.retained_parent_watch()
    if parent is not None and not parent._record.ready:
        # A failed/uncertain parent start must resolve before consuming the
        # lifecycle attempt. Ordinary ready reader stays active through sends.
        try:
            parent.close()
        except BaseException as error:
            _remember(owner, error)
            if not parent.retired or root._receiving:
                return False
    flow = source.retained_first_call()
    if flow is not None:
        try:
            _retire_flow(flow)  # Only actual original VM join, not outer close.
        except BaseException as error:
            _remember(owner, error)
            if not flow.retired:
                return False
        with record.lock:
            record.result = flow.result
    _remember(owner)
    if answer and not owner.private_causes and flow is not None and flow.completed:
        try:
            source.publish_answer()
        except BaseException as error:
            _remember(owner, error)
    publication = source.retained_answer_publication()
    if publication is not None and not publication.retired:
        try:
            publication.finish_cleanup()  # Release only ended original loan, no resend.
        except BaseException as error:
            _remember(owner, error)
            if not publication.retired:
                return False
    # Cleanup DATA is allowed after logical stop, still under the original cut.
    # A pending native/body join returns above before consuming this once attempt.
    source._state.stop.set()
    if source.retained_lifecycle_publication() is None:
        try:
            source.publish_lifecycle()
        except BaseException as error:
            _remember(owner, error)
    lifecycle = source.retained_lifecycle_publication()
    if lifecycle is not None and not lifecycle.retired:
        try:
            lifecycle.finish_cleanup()
        except BaseException as error:
            _remember(owner, error)
            if not lifecycle.retired:
                return False
    parent = root.retained_parent_watch()
    if parent is not None:
        try:
            parent.close()
        except BaseException as error:
            _remember(owner, error)
            # Includes interrupted logical reader-token release after native join.
            if not parent.retired or root._receiving:
                return False
    root.close()
    with record.lock:
        record.closing = threading.current_thread()  # Only after all borrowers retire.
    try:
        try:
            source.close()
        except BaseException as error:
            _remember(owner, error)
            if not source._state.finished:
                return False
        try:
            root.finish()
        except BaseException as error:
            _remember(owner, error)
            if not root._finished or not root._root._finished:
                return False
        _remember(owner)
        with record.lock:
            record.retired = True
            record.completed = (not record.errors and flow is not None and flow.completed
                and publication is not None and publication.published
                and lifecycle is not None and lifecycle.published)
        return True
    finally:
        with record.lock:
            record.closing = None


def _verdict(owner):
    if not owner.retired:
        raise MailboxCoordinatorPending(owner)
    causes = owner.private_causes
    if len(causes) == 1:
        raise causes[0]
    if causes:
        raise BaseExceptionGroup('original mailbox coordinator failures', list(causes)) from None


class MailboxCoordinator(_PrivateOwner):
    """Retained actual ordered cleanup and historical DATA, never accounting."""
    __slots__ = ('_startup', '_record')

    def __init__(self):
        raise TypeError('actual original startup coordinator invocation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox coordinator cannot be extended')

    @property
    def private_causes(self):
        return self._record.causes()

    @property
    def result(self):
        with self._record.lock:
            return self._record.result

    @property
    def caller_joined(self):
        with self._record.lock:
            return self._record.caller_joined

    @property
    def retired(self):
        with self._record.lock:
            return self._record.retired

    @property
    def completed(self):
        """Local flow/answer/lifecycle/cleanup DATA, not successful Node receipt."""
        with self._record.lock:
            return self._record.completed

    def is_same_coordinator(self, other):
        return (type(other) is MailboxCoordinator and self._startup is other._startup
                and self._record is other._record)

    def finish_cleanup(self):
        record = self._record
        if not record.finish_lock.acquire(blocking=False):
            raise MailboxCoordinatorPending(self)
        try:
            with record.lock:
                if record.active is not None:
                    raise MailboxCoordinatorPending(self)
                record.active = threading.current_thread()
            self._startup.close()
            self._startup._sources.stop.set()
            if not record.retired:
                _drain(self, answer=False)  # Never begin/repeat ordinary work or answer.
        finally:
            with record.lock:
                # Another active invocation was not ours to clear.
                if record.active is threading.current_thread():
                    record.active = None
            record.finish_lock.release()
        _verdict(self)

    def __repr__(self):
        return '<MailboxCoordinator original joined custody/DATA; no completion grant>'


def _run(root):
    if type(root) is not MailboxStartup:
        raise store.Refused('actual original mailbox startup required')
    source = root.retained_profile_sources()
    if source is None:
        raise store.Refused('actual original prepared mailbox source required')
    state, record = source._state, _Coordinator()
    with state.lock:
        with root._lock:
            if (root._coordinator is not None or root._parent is not None or root._receiving
                    or root._publishing or state.first_call is not None or state.producer is not None
                    or state.execution_job is not None or state.execution_attempted
                    or state.answer is not None or state.lifecycle is not None):
                raise store.Refused('unclaimed original mailbox coordinator components required')
            object.__setattr__(root, '_coordinator', record)  # Before guards/Thread constructor.
    owner = _alias(root, record)
    record.finish_lock.acquire()
    try:
        try:
            _prepared_vm(source)
            record.thread = threading.Thread(target=_call, args=(owner,), name='mailbox-original-caller')
            root.start_parent_watch()
            _prepared_vm(source)
            with record.lock:
                record.native_attempted = True  # All start exceptions retain uncertainty.
            record.thread.start()
        except BaseException as error:
            _remember(owner, error)
        _drain(owner, answer=True)
    except BaseException as error:
        _remember(owner, error)
    finally:
        with record.lock:
            record.active = None
        record.finish_lock.release()
    _verdict(owner)
    return owner
