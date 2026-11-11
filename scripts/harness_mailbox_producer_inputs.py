"""Original mailbox producer input/FIFO custody; no Call, export or execution."""
import fcntl
import io
import os
import stat
import threading
import weakref

from harness_guest_input_capsule import _PrivateOwner
import harness_private_store as store


def _close_reader(handle):
    handle.close()


class MailboxProducerInputs(_PrivateOwner):
    """Once-prepared original input and fixed request reader, retained by root.

    No request has been read. There is no raw descriptor getter, new deadline,
    Call/source-slot/lease export, runtime query, key read or execution grant.
    """
    __slots__ = ('_state_ref', '_lock', '_reader', '_file', '_prepared', '_closed',
                 '_deadline', '_primary', '_errors')

    def __init__(self):
        raise TypeError('original mailbox producer preparation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox producer inputs cannot be extended')

    def _state(self):
        state = self._state_ref()
        startup = state.startup() if state is not None else None
        if (state is None or startup is None or startup._sources is not state
                or state.producer is not self or self._deadline != state.deadline):
            raise store.Refused('same original mailbox producer inputs required')
        return state

    def _check_files(self, state):
        with self._lock:
            if (self._closed or not self._prepared or self._reader < 0
                    or self._file is None or self._file.closed or self._file.fileno() != self._reader):
                raise store.Refused('closed or incomplete mailbox producer inputs')
            if (state.vm is None or len(state.vm._fifos) != 2
                    or tuple(row[0] for row in state.vm._fifos) != ('inference.in', 'inference.out')):
                raise store.Refused('original mailbox request FIFO required')
            original = os.fstat(state.vm._fifos[1][1])  # Actual still-held VM handle.
            held = os.fstat(self._reader)
            named = os.stat('inference.out', dir_fd=state.work.fd, follow_symlinks=False)
            for row in (original, held, named):
                if (not stat.S_ISFIFO(row.st_mode) or row.st_dev != state.work.device
                        or row.st_uid != os.geteuid() or row.st_nlink != 1
                        or stat.S_IMODE(row.st_mode) != 0o600
                        or (row.st_dev, row.st_ino) != (original.st_dev, original.st_ino)):
                    raise store.Refused('same private mailbox request FIFO required')
            if (os.get_inheritable(self._reader)
                    or self._file.writable()
                    or fcntl.fcntl(self._reader, fcntl.F_GETFL) & os.O_ACCMODE not in (os.O_RDONLY, os.O_RDWR)
                    or not fcntl.fcntl(self._reader, fcntl.F_GETFL) & os.O_NONBLOCK):
                raise store.Refused('private nonblocking mailbox request reader required')
            store.no_extended_acl(self._reader)

    def check(self):
        """Actual held metadata inspection; this permits no request read or use."""
        state = self._state()
        with state.lock:
            state.check_profiles()
            from harness_mailbox_work import _check_work
            _check_work(state)
            self._check_files(state)

    def check_preparation(self):
        state = self._state()
        with state.lock:
            state.guard()
            self.check()
            state.guard()

    @property
    def deadline(self):
        """Original immutable cut DATA, never a renewed use allowance."""
        return self._deadline

    @property
    def private_causes(self):
        with self._lock:
            return tuple(([self._primary] if self._primary is not None else []) + self._errors)

    def is_same_inputs(self, other):
        return type(other) is MailboxProducerInputs and other is self

    def close(self):
        """Retire the one reader exactly once; preserve any original close error."""
        with self._lock:
            object.__setattr__(self, '_closed', True)
            handle = self._file
            object.__setattr__(self, '_file', None)
            object.__setattr__(self, '_reader', -1)  # Never retry an ambiguously closed number.
            if handle is not None:
                try:
                    _close_reader(handle)
                except BaseException as error:
                    self._errors.append(error)
            if len(self._errors) == 1:
                raise self._errors[0]
            if self._errors:
                raise BaseExceptionGroup('mailbox producer input close failures', self._errors)

    def __repr__(self):
        return '<MailboxProducerInputs original input/FIFO; no Call or use permit>'


def _prepare(source):
    from harness_mailbox_sources import MailboxProfileSources
    if type(source) is not MailboxProfileSources:
        raise store.Refused('original mailbox profile sources required')
    state = source._state
    startup = state.startup()
    if startup is None or not source.is_bound_to(startup):
        raise store.Refused('original mailbox startup sources required')
    owner = object.__new__(MailboxProducerInputs)
    for name, value in (('_state_ref', weakref.ref(state)), ('_lock', threading.RLock()),
                        ('_reader', -1), ('_file', None), ('_prepared', False), ('_closed', False),
                        ('_deadline', state.deadline), ('_primary', None), ('_errors', [])):
        object.__setattr__(owner, name, value)
    with state.lock:
        if state.producer is not None:
            raise store.Refused('original mailbox producer inputs already claimed')
        state.producer = owner  # Before checks/open: root owns failed factories too.
        try:
            state.guard()
            state.check()
            if not state.work_prepared:
                raise store.Refused('original prepared mailbox work required')
            # /dev/fd aliases only the actual still-held original request FIFO.
            # Native FileIO acquires/owns the copy before Python bookkeeping;
            # there is no Python opener returning an unowned raw integer.
            # macOS may retain RDWR descriptor access on this read-only FileIO
            # interface. This is private host custody, not FD confinement.
            object.__setattr__(owner, '_file', io.FileIO('/dev/fd/' + str(state.vm._fifos[1][1]), 'r'))
            object.__setattr__(owner, '_reader', owner._file.fileno())
            os.set_inheritable(owner._reader, False)
            os.set_blocking(owner._reader, False)
            object.__setattr__(owner, '_prepared', True)
            owner.check_preparation()
            return owner
        except BaseException as initial:
            if state.primary is None:
                state.primary = initial
            object.__setattr__(owner, '_primary', initial)
            object.__setattr__(owner, '_prepared', False)
            try:
                owner.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('mailbox producer preparation and cleanup failed',
                                         [initial, cleanup]) from None
            raise
