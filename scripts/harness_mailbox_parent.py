"""Original post-Execute EOF watcher and actual joined custody; no work permission."""
import selectors
import threading
import time

from harness_data_control import FixedDataControl
from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_producer_execution import _prepared_vm
from harness_mailbox_startup import MailboxStartup
import harness_private_store as store


class _Parent:
    def __init__(self):
        self.lock, self.finish_lock = threading.RLock(), threading.Lock()
        self.stop = threading.Event()
        self.entered, self.exited = threading.Event(), threading.Event()
        self.preparing, self.ready = True, False
        self.native_attempted = self.joined = self.retired = False
        self.channel = self.thread = self.reason = None
        self.errors = []

    def causes(self):
        with self.lock:
            return tuple(self.errors)


class MailboxParentPending(RuntimeError):
    """Keep actual startup/reader/thread and outer scopes through cleanup."""
    def __init__(self, owner):
        super().__init__('original mailbox parent reader cleanup remains owned')
        self.owner, self.startup = owner, owner._startup

    @property
    def causes(self):
        return self.owner.private_causes

    def finish_cleanup(self):
        self.owner.close()  # Cleanup only; outer source/root finish is still explicit.


def _alias(startup, record):
    if (type(startup) is not MailboxStartup or type(record) is not _Parent
            or startup._parent is not record):
        raise store.Refused('actual retained original mailbox parent required')
    owner = object.__new__(MailboxParentWatch)
    for name, value in (('_startup', startup), ('_record', record)):
        object.__setattr__(owner, name, value)
    return owner


def _reason(record, value):
    with record.lock:
        if record.reason is None:
            record.reason = value


def _remember(owner, error):
    root, record = owner._startup, owner._record
    with record.lock:
        if not any(prior is error for prior in record.errors):
            record.errors.append(error)
    # First actual failure precedes the sibling readers' cancellation. Never
    # hold a parent-state lock while taking source or startup locks.
    state = root._sources
    if state is not None:
        with state.lock:
            if state.primary is None:
                state.primary = error
    record.stop.set()
    root.close()


def _physical(owner):
    root, record = owner._startup, owner._record
    with root._lock:
        if (root._parent is not record or root._receiving is not record
                or record.channel is not root._control
                or root._root._control is not record.channel
                or type(record.channel) is not FixedDataControl):
            raise store.Refused('same original claimed mailbox parent pipes required')
        root._root.check()
        record.channel.check()


def _watch(owner):
    root, record = owner._startup, owner._record
    record.entered.set()
    try:
        with selectors.DefaultSelector() as selector:
            _physical(owner)
            selector.register(record.channel, selectors.EVENT_READ)
            while True:
                if record.stop.is_set() or root.is_set():
                    _reason(record, 'stopped');return
                remaining = root.deadline-time.monotonic()
                if remaining <= 0:
                    _reason(record, 'deadline');root.close();return
                if not selector.select(min(.02, remaining)):
                    continue
                if record.stop.is_set() or root.is_set():
                    continue
                if time.monotonic() >= root.deadline:
                    continue
                _physical(owner)
                if record.stop.is_set() or root.is_set() or time.monotonic() >= root.deadline:
                    continue
                try:
                    piece = record.channel.recv(1)
                except (BlockingIOError, InterruptedError):
                    continue
                if piece:
                    _reason(record, 'unexpected_input')
                    _remember(owner, store.Refused('extra original mailbox parent input'))
                else:
                    _reason(record, 'parent_closed');root.close()
                return
    except BaseException as error:
        _reason(record, 'reader_error')
        _remember(owner, error)
    finally:
        record.exited.set()  # Body exit does not retire native thread custody.


def _require_retired(startup):
    with startup._parent.lock:
        if not startup._parent.retired:
            raise MailboxParentPending(_alias(startup, startup._parent))


class MailboxParentWatch(_PrivateOwner):
    """One fixed actual reader; reason/join observations are DATA only."""
    __slots__ = ('_startup', '_record')

    def __init__(self):
        raise TypeError('actual original startup parent factory required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox parent cannot be extended')

    @property
    def private_causes(self):
        return self._record.causes()

    @property
    def reason(self):
        with self._record.lock:
            return self._record.reason

    @property
    def joined(self):
        with self._record.lock:
            return self._record.joined

    @property
    def retired(self):
        with self._record.lock:
            return self._record.retired

    def is_same_watch(self, other):
        return (type(other) is MailboxParentWatch and self._startup is other._startup
                and self._record is other._record)

    def close(self):
        """Stop admission, consume original join, release sole read token only.

        Actual I/O/start/join causes stay inspectable; cleanup does not erase
        them or manufacture work success. Outer source/root close is separate.
        """
        root, record = self._startup, self._record
        record.stop.set();root.close()
        if not record.finish_lock.acquire(blocking=False):
            raise MailboxParentPending(self)
        try:
            with record.lock:
                retiring = not record.retired
                if retiring and record.preparing:
                    raise MailboxParentPending(self)
                thread, attempted = record.thread, record.native_attempted
                if retiring and attempted and (thread is threading.current_thread() or thread.ident is None):
                    raise MailboxParentPending(self)
            if retiring and attempted:
                try:
                    thread.join()  # No source/startup/parent state lock spans this wait.
                    if thread.is_alive():
                        raise store.Refused('original mailbox parent join unconfirmed')
                except BaseException as error:
                    _remember(self, error)
                    raise MailboxParentPending(self) from error
            if retiring:
                with record.lock:
                    record.joined = attempted
                    record.retired = True
                    if not attempted:
                        record.thread = None  # Proven no native attempt, not inferred from ident.
                if attempted and not record.exited.is_set():
                    _remember(self, store.Refused('original mailbox parent target exit not observed'))
            # A prior interruption after join/retirement must not strand this
            # token. Repeat only this logical release, never a native close/join.
            with root._lock:
                if root._receiving is record:
                    object.__setattr__(root, '_receiving', False)
        except MailboxParentPending:
            raise
        except BaseException as error:
            _remember(self, error)
            raise MailboxParentPending(self) from error
        finally:
            record.finish_lock.release()

    def __repr__(self):
        return '<MailboxParentWatch original sole reader custody; no grant>'


def _start(root):
    if type(root) is not MailboxStartup:
        raise store.Refused('actual original mailbox startup required')
    record = _Parent()
    with root._lock:
        if root._parent is not None or root._receiving:
            raise store.Refused('original mailbox parent already claimed or reader active')
        object.__setattr__(root, '_parent', record)  # Before guards/Thread allocation.
        object.__setattr__(root, '_receiving', record)  # Through actual join, not just body exit.
    owner = _alias(root, record)
    try:
        source = root.retained_profile_sources()
        if source is None:
            raise store.Refused('actual prepared original mailbox sources required')
        _prepared_vm(source)
        state = source._state
        if state.first_call is not None or state.producer is not None or state.execution_job is not None \
                or state.execution_attempted:
            raise store.Refused('original parent before producer/execution required')
        record.channel = root._control
        _physical(owner)
        record.thread = threading.Thread(target=_watch, args=(owner,), name='mailbox-original-parent')
        _prepared_vm(source)
        with record.lock:
            record.native_attempted = True  # Every exception after this remains uncertain.
        record.thread.start()
        with record.lock:
            record.ready = True  # DATA; EOF/fault may already have stopped work.
        return owner
    except BaseException as error:
        _remember(owner, error)
        raise
    finally:
        with record.lock:
            record.preparing = False
