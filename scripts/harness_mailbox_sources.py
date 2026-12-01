"""Original protected mailbox sources/VM bridge; no key or Node authority."""
from contextlib import ExitStack
import threading
import weakref
from urllib.parse import urlsplit

from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_provider import MODEL
from harness_mailbox_startup import MailboxStartup
from harness_mailbox_startup_wire import MailboxSystemStartupData
import harness_private_store as store
from harness_provider_fixture import ENDPOINT, HOST, HeldBytes
from harness_provider_profile import QualifiedProviderProfile
from harness_runtime_profile import QualifiedProfile, _preparation_guard


class _Cancelled:
    def __init__(self, startup, stop):
        self.startup = weakref.ref(startup)
        self.stop = stop

    def is_set(self):
        startup = self.startup()
        return self.stop.is_set() or startup is None or startup.is_set()


class _ProfileSources:
    """Actual retained file state, with no strong startup/handle backreference."""
    def __init__(self, startup):
        self.startup = weakref.ref(startup)
        self.deadline = startup.deadline
        self.offer = startup.offer
        self.stack = ExitStack()
        self.lock = threading.RLock()
        self.stop = threading.Event()
        self.signal = _Cancelled(startup, self.stop)
        self.runtime = self.provider = self.certificate = self.certificate_directory = None
        self.artifacts = self.boot = self.work = self.marker = self.vm = None
        self.producer = None
        self.producers = []
        self.execution_attempted = False
        self.execution_active = self.execution_result = None
        self.execution_job = None
        self.first_call = None
        self.answer = None
        self.lifecycle = None
        self.work_attempted = self.work_prepared = False
        self.prepared = self.closed = self.finished = False
        self.primary = None
        self.errors = []

    def guard(self):
        startup = self.startup()
        if self.closed or startup is None:
            raise store.Refused('closed original mailbox profile sources')
        startup.check_preparation()
        _preparation_guard(self.deadline, self.signal.is_set)

    def check_profiles(self):
        if self.closed or not self.prepared:
            raise store.Refused('incomplete or closed mailbox profile sources')
        self.runtime.check()
        self.provider.check()
        if not self.system:
            if not self.certificate_directory.still_named_by(self.provider.root):
                raise store.Refused('original mailbox certificate directory changed')
            self.certificate.check()

    @property
    def system(self):
        return type(self.offer) is MailboxSystemStartupData

    def check(self):
        self.check_profiles()
        if self.work_attempted:
            from harness_mailbox_work import _check_work
            _check_work(self)
        for producer in self.producers:
            if producer._prepared and not producer._closed:
                producer._check_files(self)

    def remember_close(self, error):
        if not any(prior is error for prior in self.errors):
            self.errors.append(error)

    def close(self):
        self.stop.set()  # Cancel even while preparation/inspection holds the lock.
        with self.lock:
            self.closed = True
            if not self.finished:
                from harness_mailbox_coordinator import _require_retired as coordinator_retired
                coordinator_retired(self.startup())
                if self.lifecycle is not None:
                    from harness_mailbox_lifecycle_publish import _require_retired as lifecycle_retired
                    lifecycle_retired(self)
                if self.answer is not None:
                    from harness_mailbox_answer_publish import _require_retired as answer_retired
                    answer_retired(self)
                if self.first_call is not None:
                    from harness_mailbox_first_call import _require_retired as first_call_retired
                    first_call_retired(self)
                if self.execution_job is not None:
                    from harness_mailbox_vm_job import _require_retired
                    _require_retired(self)  # No native join while state.lock is held.
                if self.execution_active is not None:
                    from harness_mailbox_producer_execution import MailboxProducerExecutionPending
                    # No native wait under state.lock. The complete invocation
                    # must return before any borrowed profile/work FD retires.
                    raise MailboxProducerExecutionPending(
                        MailboxProfileSources._alias(self.startup(), self))
                startup = self.startup()
                if startup is not None and startup._parent is not None:
                    from harness_mailbox_parent import _require_retired as parent_retired
                    parent_retired(startup)
                for producer in reversed(self.producers):
                    from harness_mailbox_producer_inputs import _MailboxProducerPending
                    try:
                        producer.close()
                    except _MailboxProducerPending:
                        # No wait under state.lock: read completion rechecks this
                        # same lock. Keep all outer scopes until explicit retry.
                        raise
                    except BaseException as error:
                        self.remember_close(error)
                # The actual consumer closes before any borrowed source/work
                # descriptor. A same-thread active consumer can refuse close;
                # preserve its complete outer scopes until a later close.
                if self.vm is not None and not self.vm._closed:
                    try:
                        self.vm.close()
                    except BaseException as error:
                        self.remember_close(error)
                    if not self.vm._closed:
                        self.raise_close_errors()
                        raise store.Refused('active mailbox consumer retains source scopes')
                try:
                    self.stack.close()
                except BaseException as error:
                    self.remember_close(error)
                finally:
                    self.finished = True
            self.raise_close_errors()

    def raise_close_errors(self):
        if len(self.errors) == 1:
            raise self.errors[0]
        if self.errors:
            raise BaseExceptionGroup('mailbox profile source close failures', self.errors)


class MailboxProfileSources(_PrivateOwner):
    """Alias of once-claimed actual startup-retained protected sources.

    All returned settings/identity observations are DATA. The actual startup
    retains this state through handle loss and refuses premature pipe cleanup.
    Profile loading creates no work or boot scope. Explicit file preparation
    starts no command/VM and creates no Node/root/Call, credential or grant.
    """
    __slots__ = ('_startup', '_state')

    def __init__(self):
        raise TypeError('actual mailbox startup profile preparation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox profile sources cannot be extended')

    @classmethod
    def _alias(cls, startup, state):
        if (type(startup) is not MailboxStartup or type(state) is not _ProfileSources
                or startup._sources is not state or state.startup() is not startup):
            raise store.Refused('actual retained mailbox profile sources required')
        owner = object.__new__(cls)
        object.__setattr__(owner, '_startup', startup)
        object.__setattr__(owner, '_state', state)
        return owner

    @classmethod
    def from_startup(cls, startup):
        if type(startup) is not MailboxStartup:
            raise store.Refused('original mailbox pipe/input owner required')
        state = _ProfileSources(startup)
        # Allocate the handle before installing state or opening any file.
        owner = object.__new__(cls)
        object.__setattr__(owner, '_startup', startup)
        object.__setattr__(owner, '_state', state)
        try:
            with state.lock:
                startup._claim_profile_sources(state)
                state.guard()
                state.runtime = state.stack.enter_context(QualifiedProfile(
                    state.offer.runtime_profile, deadline=state.deadline, cancel=state.signal.is_set))
                state.guard()
                state.provider = state.stack.enter_context(QualifiedProviderProfile(state.offer.provider_profile))
                if state.system:
                    if urlsplit(state.provider.settings.endpoint).hostname == HOST:
                        raise store.Refused('protected system mailbox provider profile required')
                else:
                    if state.provider.settings.endpoint != ENDPOINT or state.provider.settings.model != MODEL:
                        raise store.Refused('fixed synthetic mailbox provider profile required')
                    state.guard()
                    parent, _, name = state.offer.certificate.rpartition('/')
                    if not parent:
                        raise store.Refused('protected mailbox certificate directory required')
                    state.certificate_directory = state.stack.enter_context(
                        state.provider.root.walk(parent, private=True))
                    data = state.certificate_directory.read_file(name, maximum=4096)
                    if not data.startswith(b'-----BEGIN CERTIFICATE-----'):
                        raise store.Refused('fixed mailbox certificate data required')
                    state.certificate = state.stack.enter_context(
                        HeldBytes(state.certificate_directory, name, data, maximum=4096))
                state.guard()
                state.prepared = True
                state.check()
                state.guard()
            return owner
        except BaseException as initial:
            state.primary = initial
            try:
                state.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('mailbox profile preparation and cleanup failed', [initial, cleanup]) from None
            raise

    @property
    def deadline(self):
        return self._state.deadline

    @property
    def provider_settings(self):
        """Immutable operator intent, not credentials or current admission."""
        if not self._state.prepared:
            raise store.Refused('complete mailbox profile data required')
        return self._state.provider.settings

    @property
    def private_causes(self):
        state = self._state
        causes = []
        for error in ([state.primary] if state.primary is not None else []) + state.errors:
            if not any(prior is error for prior in causes):
                causes.append(error)
        if state.execution_attempted and state.vm is not None:
            for error in state.vm.private_causes:
                if not any(prior is error for prior in causes):
                    causes.append(error)
        if state.execution_job is not None:
            for error in state.execution_job.causes():
                if not any(prior is error for prior in causes):
                    causes.append(error)
        if state.first_call is not None:
            for error in state.first_call.causes():
                if not any(prior is error for prior in causes):
                    causes.append(error)
        if self._startup._parent is not None:
            for error in self._startup._parent.causes():
                if not any(prior is error for prior in causes):
                    causes.append(error)
        if state.answer is not None:
            for error in state.answer.causes():
                if not any(prior is error for prior in causes):
                    causes.append(error)
        if state.lifecycle is not None:
            for error in state.lifecycle.causes():
                if not any(prior is error for prior in causes):
                    causes.append(error)
        if self._startup._coordinator is not None:
            for error in self._startup._coordinator.causes():
                if not any(prior is error for prior in causes):
                    causes.append(error)
        return tuple(causes)

    def publish_lifecycle(self):
        """Once stop work and send actual bounded original lifecycle DATA."""
        from harness_mailbox_coordinator import _require_invoker
        _require_invoker(self._startup)
        from harness_mailbox_lifecycle_publish import _publish
        return _publish(self)

    def retained_lifecycle_publication(self):
        """Actual active/failed/retired snapshot publisher; no new send or grant."""
        from harness_mailbox_lifecycle_publish import _alias
        with self._state.lock:
            return _alias(self._startup, self._state.lifecycle) if self._state.lifecycle is not None else None

    def publish_answer(self):
        """Once send bounded answer DATA from this original completed flow."""
        from harness_mailbox_coordinator import _require_invoker
        _require_invoker(self._startup)
        from harness_mailbox_answer_publish import _publish
        return _publish(self)

    def retained_answer_publication(self):
        """Actual active/failed/retired publisher custody; never a new send."""
        from harness_mailbox_answer_publish import _alias
        with self._state.lock:
            return _alias(self._startup, self._state.answer) if self._state.answer is not None else None

    def run_first_call(self):
        """Once coordinate the actual first Call and fixed VM job; no arguments."""
        from harness_mailbox_coordinator import _require_invoker
        _require_invoker(self._startup, caller=True)
        from harness_mailbox_first_call import _run
        return _run(self)

    def run_calls(self):
        """Once service ordered original Calls and join the one actual VM job."""
        from harness_mailbox_coordinator import _require_invoker
        _require_invoker(self._startup, caller=True)
        from harness_mailbox_first_call import _run_ordered
        return _run_ordered(self)

    def retained_first_call(self):
        """Actual controller/result/error custody, including failed cleanup."""
        from harness_mailbox_first_call import _alias
        with self._state.lock:
            return _alias(self._startup, self._state.first_call) if self._state.first_call is not None else None

    def prepare_execution_job(self):
        """Once retain the fixed original VM thread job; starts nothing."""
        from harness_mailbox_coordinator import _require_invoker
        _require_invoker(self._startup, caller=True)
        from harness_mailbox_vm_job import _prepare
        return _prepare(self)

    def retained_execution_job(self):
        """Actual retained job, including failed/retired custody; never a new grant."""
        from harness_mailbox_vm_job import _alias
        with self._state.lock:
            job = self._state.execution_job
            return _alias(self._startup, job) if job is not None else None

    def execute(self):
        """Once execute this original's VM after actual execution reception.

        Synchronous invocation; its caller retains/joins any calling thread.
        Actual VM cleanup completes before return, and observations remain DATA.
        No command, port, body, descriptor, result or cut can be supplied.
        """
        from harness_mailbox_producer_execution import _execute
        if self._startup._coordinator is not None and self._state.execution_job is None:
            raise store.Refused('original coordinator owns fixed VM execution')
        return _execute(self)

    @property
    def execution_result(self):
        """Actual retained VM observation DATA, including after source close."""
        return self._state.execution_result

    def prepare_work(self):
        """Once prepare boot/private VM files from this actual startup only.

        Starts no command or VM. A failed first attempt closes and retains its
        original sources and causes; it cannot be retried with renewed inputs.
        """
        from harness_mailbox_work import _prepare_work
        state = self._state
        with state.lock:
            if state.work_attempted:
                raise store.Refused('original mailbox work preparation already claimed')
            state.work_attempted = True
            try:
                state.guard()
                state.check_profiles()
                _prepare_work(state)
                state.work_prepared = True
                state.check()
                state.guard()
                return self
            except BaseException as initial:
                state.primary = initial
                try:
                    state.close()
                except BaseException as cleanup:
                    raise BaseExceptionGroup('mailbox work preparation and cleanup failed', [initial, cleanup]) from None
                raise

    def prepare_producer_inputs(self):
        """Once retain original input/work and fixed request FIFO; no read/start."""
        from harness_mailbox_coordinator import _require_invoker
        _require_invoker(self._startup, caller=True)
        from harness_mailbox_producer_inputs import _prepare
        return _prepare(self)

    def retained_producer_inputs(self):
        """Actual completed custody, including after close; never new permission."""
        with self._state.lock:
            owner = self._state.producer
            return owner if owner is not None and owner._prepared else None

    @property
    def work_relative(self):
        """Retained path DATA, not work custody or continuing permission."""
        if self._state.work is None:
            raise store.Refused('original mailbox work absent')
        return self._state.work.relative

    def prepared_arguments(self):
        """Fixed argv DATA only, under the original preparation cut/cancel."""
        with self._state.lock:
            self.check_preparation()
            if not self._state.work_prepared:
                raise store.Refused('complete original mailbox files required')
            result = self._state.vm.arguments(self._state.offer.host_control_port)
            self.check_preparation()
            return result

    def is_bound_to(self, startup):
        return (type(startup) is MailboxStartup and self._startup is startup
                and startup._sources is self._state)

    def is_same_sources(self, other):
        return type(other) is MailboxProfileSources and self._state is other._state

    def check(self):
        """Held metadata/bytes inspection, available after cut or cancellation."""
        with self._state.lock:
            self._state.check()

    def check_preparation(self):
        with self._state.lock:
            self._state.guard()
            self._state.check()
            self._state.guard()

    def close(self):
        self._state.close()

    def __enter__(self):
        try:
            self.check_preparation()
            return self
        except BaseException:
            self.close()
            raise

    def __exit__(self, *_):
        self.close()

    def __repr__(self):
        return '<MailboxProfileSources original retained files; no launch permit>'
