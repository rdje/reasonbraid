"""Private checked mailbox stdin/native scope; no public command or grant API."""
from contextlib import contextmanager
import fcntl
import os
import signal
import stat
import threading
import weakref

from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_source_channel import _operation
from harness_mailbox_source_credential import MailboxSourceCredential, PREFIX, SUFFIX
import harness_private_store as store
from harness_startup_rights import _startup, _drain, _raise_cleanup


class _MailboxSourceStdin(_PrivateOwner):
    """Root-retained actual pipe; only the fixed native engine borrows its FD."""
    __slots__ = ('_root', '_credential', '_fd', '_writer', '_pin', '_complete',
                 '_closed', '_errors', '_lock')

    def __init__(self):
        raise TypeError('original matched mailbox stdin preparation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox source stdin cannot be extended')

    def check(self, *, complete=True):
        with self._lock:
            root = self._root()
            if (root is None or root._stdin_state is not self or self._closed
                    or self._errors or self._fd < 0 or complete and not self._complete):
                raise store.Refused('live original mailbox stdin required')
            self._credential.check()
            held = os.fstat(self._fd)
            pin = (held.st_dev, held.st_ino, held.st_mode, held.st_uid)
            if (pin != self._pin or not stat.S_ISFIFO(held.st_mode)
                    or held.st_uid != os.geteuid() or os.get_inheritable(self._fd)
                    or fcntl.fcntl(self._fd, fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY):
                raise store.Refused('original readonly mailbox stdin pipe required')

    def _engine_fd(self, deadline, cancel, input_asset):
        self.check()
        root = self._root()
        with root._lock:
            active = root._native_active
            if (active is None or active[1] is not self or active[2] != threading.get_ident()
                    or input_asset is not None or cancel is not root._cancel
                    or deadline > root.deadline):
                raise store.Refused('original active mailbox native stdin scope required')
            root._guard()
            return self._fd

    def close(self):
        with self._lock:
            object.__setattr__(self, '_closed', True)
            descriptors = tuple(fd for fd in (self._fd, self._writer) if fd >= 0)
            object.__setattr__(self, '_fd', -1)
            object.__setattr__(self, '_writer', -1)
            self._errors.extend(_drain(descriptors))
            _raise_cleanup(self._errors)

    def __repr__(self):
        return '<private mailbox source stdin; redacted>'


def _prepare(credential):
    if type(credential) is not MailboxSourceCredential:
        raise store.Refused('actual matched mailbox credential required')
    root = credential._startup
    with _operation(root, '_stdin_attempted', writing=False):
        _startup()  # Fixed preparation precedes all watchers/native consumers.
        credential.check()
        source = object.__new__(_MailboxSourceStdin)
        for name, value in (('_root', weakref.ref(root)), ('_credential', credential._state),
                            ('_fd', -1), ('_writer', -1), ('_pin', None),
                            ('_complete', False), ('_closed', False),
                            ('_errors', []), ('_lock', threading.RLock())):
            object.__setattr__(source, name, value)
        with root._lock:
            root._guard()
            object.__setattr__(root, '_stdin_state', source)
        saved = signal.pthread_sigmask(signal.SIG_BLOCK,
            signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP})
        try:
            reader, writer = os.pipe()
            object.__setattr__(source, '_fd', reader)
            object.__setattr__(source, '_writer', writer)
        finally:
            # Both actual ends are retained before any Python signal can run.
            signal.pthread_sigmask(signal.SIG_SETMASK, saved)
        data = PREFIX+credential._state._value+SUFFIX
        fcntl.fcntl(writer, fcntl.F_SETFL, fcntl.fcntl(writer, fcntl.F_GETFL) | os.O_NONBLOCK)
        offset = 0
        while offset < len(data):
            credential.check()
            root._guard(min(root.deadline, root.startup_started+5))
            count = os.write(writer, data[offset:])
            if count <= 0:
                raise store.Refused('mailbox stdin bounded pipe fill refused')
            offset += count
        object.__setattr__(source, '_writer', -1)  # Claim once before native close.
        try:
            os.close(writer)
        except BaseException as error:
            source._errors.append(error)
            raise
        held = os.fstat(reader)
        object.__setattr__(source, '_pin', (held.st_dev, held.st_ino, held.st_mode, held.st_uid))
        source.check(complete=False)
        with root._lock:
            root._guard(min(root.deadline, root.startup_started+5))
            object.__setattr__(source, '_complete', True)
        return source


@contextmanager
def _native_use(source):
    """One fixed operation retains actual inputs through native cleanup/unwind."""
    if type(source) is not _MailboxSourceStdin:
        raise store.Refused('actual original mailbox stdin required')
    root = source._root()
    if root is None:
        raise store.Refused('actual original mailbox source root required')
    token = object()
    with root._lock:
        if root._native_used:
            raise store.Refused('original mailbox native use already attempted')
        object.__setattr__(root, '_native_used', True)
        root._guard()
    source.check()
    with root._lock:
        root._guard()
        object.__setattr__(root, '_native_active', (token, source, threading.get_ident()))
    failures, pending = [], None
    try:
        yield
    except BaseException as error:
        failures.append(error)
        with root._lock:
            if root._failure is None:
                object.__setattr__(root, '_failure', error)
        import harness_monitored_worker as monitor
        if isinstance(error, monitor.CleanupPending):
            pending = error
            with root._lock:
                object.__setattr__(root, '_native_pending', error)
            from harness_runtime_dependencies import PublicCommandCleanupPending
            work = source._credential._inputs[2]
            owner = PublicCommandCleanupPending(error.child, work, errors=error.errors)
            try:
                owner.finish_before_unwind()
            except BaseException as cleanup:
                if cleanup is not error:
                    failures.append(cleanup)
    finally:
        # An unexpected unreaped escape retains both the actual pending Child
        # and active scope on the root; cleanup must never manufacture a join.
        if pending is None or pending.child.returncode is not None:
            with root._lock:
                if root._native_active is not None and root._native_active[0] is token:
                    object.__setattr__(root, '_native_active', None)
        _raise_cleanup(failures)
