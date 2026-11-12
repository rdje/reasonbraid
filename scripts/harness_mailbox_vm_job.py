"""Root-retained fixed original VM thread and actual join; no caller target or grant."""
import threading

from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_execution import MailboxVmResult
from harness_mailbox_producer_execution import _prepared_vm
import harness_private_store as store


class _VmJob:
    """Root-owned ledger; public aliases and the native target retain actual startup."""
    def __init__(self):
        self.lock = threading.RLock()
        self.finish_lock = threading.Lock()
        self.preparing, self.ready, self.starting = True, False, False
        self.thread = None
        self.start_attempted = self.native_attempted = False
        self.entered, self.exited = threading.Event(), threading.Event()
        self.joined = self.retired = False
        self.result = None
        self.errors = []

    def causes(self):
        with self.lock:
            return tuple(self.errors)


class MailboxVmJobPending(RuntimeError):
    """Retain actual root/job/thread through unknown start or unconsumed join."""
    def __init__(self, owner):
        super().__init__('original mailbox VM thread cleanup remains owned')
        self.owner, self.startup = owner, owner._startup

    @property
    def causes(self):
        return self.owner.private_causes

    def finish_cleanup(self):
        self.owner.finish_cleanup()


def _alias(startup, job):
    from harness_mailbox_startup import MailboxStartup
    if (type(startup) is not MailboxStartup or type(job) is not _VmJob
            or startup._sources is None or startup._sources.execution_job is not job):
        raise store.Refused('actual retained original mailbox VM job required')
    owner = object.__new__(MailboxVmJob)
    for name, value in (('_startup', startup), ('_job', job)):
        object.__setattr__(owner, name, value)
    return owner


def _remember(owner, error):
    job = owner._job
    with job.lock:
        if not any(prior is error for prior in job.errors):
            job.errors.append(error)
    state = owner._sources()._state
    with state.lock:
        if state.primary is None:
            state.primary = error
        state.stop.set()


def _run(owner):
    job = owner._job
    job.entered.set()
    try:
        result = owner._sources().execute()  # Fixed actual original VM/port/cut.
        if type(result) is not MailboxVmResult:
            raise store.Refused('actual original VM result required')
        with job.lock:
            job.result = result  # DATA can arrive after cancel/cut.
    except BaseException as error:
        _remember(owner, error)
    finally:
        job.exited.set()  # Body exit is not a native thread join.


def _retire_unused(job):
    """Caller holds job.lock. No native attempt exists on this branch."""
    if not job.preparing and not job.starting and not job.native_attempted:
        job.thread = None  # Release never-started target args; no native borrower.
        job.retired = True


def _require_retired(state):
    job = state.execution_job
    with job.lock:
        _retire_unused(job)
        if not job.retired:
            raise MailboxVmJobPending(_alias(state.startup(), job))


class MailboxVmJob(_PrivateOwner):
    """One fixed original source execution, retained before construction/start.

    Result/error observations are DATA. Actual uninterrupted native join is
    required before source cleanup; ident/entry/exit/result alone cannot retire
    custody. Unknown native starts retain all original outer files.
    """
    __slots__ = ('_startup', '_job')

    def __init__(self):
        raise TypeError('actual original source VM job factory required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('original mailbox VM job cannot be extended')

    def _sources(self):
        from harness_mailbox_sources import MailboxProfileSources
        state = self._startup._sources
        if state is None or state.execution_job is not self._job:
            raise store.Refused('same actual original mailbox VM job/root required')
        return MailboxProfileSources._alias(self._startup, state)

    @property
    def private_causes(self):
        return self._job.causes()

    @property
    def result(self):
        with self._job.lock:
            return self._job.result

    @property
    def joined(self):
        with self._job.lock:
            return self._job.joined

    @property
    def retired(self):
        with self._job.lock:
            return self._job.retired

    def is_same_job(self, other):
        return (type(other) is MailboxVmJob and self._startup is other._startup
                and self._job is other._job)

    def start(self):
        job = self._job
        with job.lock:
            if not job.ready or job.start_attempted or job.retired:
                raise store.Refused('one prepared original mailbox VM job start required')
            job.start_attempted = job.starting = True
        try:
            source = self._sources()
            _prepared_vm(source)
            if source._state.execution_attempted:
                raise store.Refused('unconsumed original VM execution required')
            with job.lock:
                job.native_attempted = True  # Before native call, including uncertain returns.
            job.thread.start()
        except BaseException as error:
            _remember(self, error)
            raise
        finally:
            with job.lock:
                job.starting = False
                if not job.native_attempted:
                    _retire_unused(job)

    def _retire(self):
        job = self._job
        if not job.finish_lock.acquire(blocking=False):
            raise MailboxVmJobPending(self)
        try:
            with job.lock:
                _retire_unused(job)
                if job.retired:
                    return
                if (job.preparing or job.starting or job.thread is threading.current_thread()
                        or job.thread.ident is None):
                    raise MailboxVmJobPending(self)
                thread = job.thread
            try:
                thread.join()  # No source/root/job lock spans this actual native wait.
                if thread.is_alive():
                    raise store.Refused('original mailbox VM thread join unconfirmed')
            except BaseException as error:
                _remember(self, error)
                raise MailboxVmJobPending(self) from error
            with job.lock:
                job.joined = job.retired = True
            if not job.exited.is_set():
                _remember(self, store.Refused('original VM target exit was not observed'))
        finally:
            job.finish_lock.release()

    def join(self):
        """Observe this actual join/result; never start or renew work."""
        with self._job.lock:
            if not self._job.start_attempted:
                raise store.Refused('actual original VM job start required before join')
        self._retire()
        errors = self.private_causes
        if len(errors) == 1:
            raise errors[0]
        if errors:
            raise BaseExceptionGroup('original mailbox VM job failures', list(errors)) from None
        if self.result is None:
            raise store.Refused('actual original VM job result required')
        return self.result

    def finish_cleanup(self):
        """Stop, consume actual join, then close the same original sources only."""
        source = self._sources()
        source._state.stop.set()
        self._retire()
        source.close()

    def __repr__(self):
        return '<MailboxVmJob original fixed VM thread custody; no grant>'


def _prepare(source):
    from harness_mailbox_sources import MailboxProfileSources
    if type(source) is not MailboxProfileSources:
        raise store.Refused('actual original mailbox profile sources required')
    state, startup = source._state, source._startup
    job = _VmJob()
    with state.lock:
        if state.first_call is not None and state.first_call.active is not threading.current_thread():
            raise store.Refused('original first-Call controller owns VM job preparation')
        if state.execution_job is not None:
            raise store.Refused('original mailbox VM job factory already claimed')
        state.execution_job = job  # Root owns failed factories before any guard/constructor.
    owner = _alias(startup, job)
    try:
        _prepared_vm(source)
        if state.execution_attempted:
            raise store.Refused('unconsumed original VM required for thread preparation')
        # Constructor never starts native work. Thread args keep actual startup
        # and files held through target entry, including a delayed unknown start.
        job.thread = threading.Thread(target=_run, args=(owner,), name='mailbox-original-vm')
        _prepared_vm(source)
        with job.lock:
            job.ready = True
        return owner
    except BaseException as error:
        _remember(owner, error)
        raise
    finally:
        with job.lock:
            job.preparing = False
