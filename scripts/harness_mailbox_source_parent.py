"""Original source parent reader; cancellation and actual joined custody only."""
import selectors
import threading
import time
import weakref

from harness_control_reader import ControlReader, finish_before_exit
from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_source_startup import MailboxSourceStartup
import harness_private_store as store
from harness_startup_rights import _raise_cleanup


class _ParentState:
    __slots__ = ('_root', '_reader', '_stop', '_reason', '_complete')

    def __init__(self, root):
        self._root, self._reader = weakref.ref(root), ControlReader(root.control)
        self._stop, self._reason, self._complete = threading.Event(), None, False

    def close(self):
        try:
            self._reader.close()
        except BaseException as error:
            self._reader.remember(error)
            # Keep actual root/inputs until even an interrupted or unknown
            # start/join is consumed. Cleanup only, no new reader or command.
            finish_before_exit(self._reader.pending)
        self._reader.raise_errors()


def _remember(root, state, error):
    state._reader.remember(error)
    with root._lock:
        if root._failure is None:
            object.__setattr__(root, '_failure', error)


def _watch(state):
    root = state._root()  # Actual live owner retained through this thread.
    try:
        if root is None:
            raise store.Refused('original source parent root lost')
        with selectors.DefaultSelector() as selector:
            selector.register(state._reader.fileno(), selectors.EVENT_READ)
            while not state._stop.is_set() and not root._cancel.is_set():
                if time.monotonic() >= root.deadline:
                    state._reason = 'deadline'
                    root.close()
                    return
                if (not selector.select(.02) or state._stop.is_set()
                        or root._cancel.is_set()):
                    continue
                try:
                    piece = state._reader.receive(1,1,deadline=root.deadline,stop=state._stop)
                except (BlockingIOError,InterruptedError):
                    continue
                state._reason = 'unexpected_input' if piece else 'parent_closed'
                if piece:
                    _remember(root,state,store.Refused('extra original source parent input'))
                root.close()
                return
    except BaseException as error:
        if root is not None:
            _remember(root,state,error)
            try:
                root.close()
            except BaseException as cleanup:
                state._reader.remember(cleanup)
        else:
            state._reader.remember(error)


def _start(root):
    if type(root) is not MailboxSourceStartup:
        raise store.Refused('actual source root required')
    with root._lock:
        if root._parent_attempted:
            raise store.Refused('source parent watcher already attempted')
        object.__setattr__(root, '_parent_attempted', True)
        root._guard()
        state = _ParentState(root)
        object.__setattr__(root, '_parent_state', state)  # Before any thread start.
    try:
        root.check_dispatch()
        state._reader.start(lambda: _watch(state),name='mailbox-source-parent',stop=state._stop)
        with root._lock:
            root._guard()
            state._complete = True
        return _alias(root,state)
    except BaseException as error:
        _remember(root,state,error)
        failures = [error]
        try:
            root.close()
        except BaseException as cleanup:
            failures.append(cleanup)
        _raise_cleanup(failures)


def _finish(root):
    if type(root) is not MailboxSourceStartup:
        raise store.Refused('actual source root required')
    failures = []
    try:
        root.close()  # A stopped watcher cannot leave new native use admitted.
    except BaseException as error:
        failures.append(error)
    state = root._parent_state
    if state is not None:
        try:
            state.close()
        except BaseException as error:
            failures.append(error)
    _raise_cleanup(failures)


class MailboxSourceParentWatch(_PrivateOwner):
    """Root-retained actual reader/thread; inspectable joined DATA, no grant."""
    __slots__ = ('_root','_state')

    def __init__(self):
        raise TypeError('actual source parent factory required')

    def __init_subclass__(cls,**kwargs):
        raise TypeError('source parent watcher cannot be extended')

    @property
    def closed(self):
        return self._state._reader.closed

    @property
    def reason(self):
        return self._state._reason

    def close(self):
        _finish(self._root)

    def __repr__(self):
        return '<MailboxSourceParentWatch private original reader; no grant>'


def _alias(root,state):
    owner = object.__new__(MailboxSourceParentWatch)
    object.__setattr__(owner,'_root',root)
    object.__setattr__(owner,'_state',state)
    return owner
