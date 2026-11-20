"""Original mailbox producer input/FIFO and raw frame custody; no Call or use grant."""
from contextlib import contextmanager
import fcntl
import io
import os
import stat
import threading
import weakref

from harness_guest_input_capsule import _PrivateOwner
import harness_inference_broker as broker
import harness_private_store as store
from harness_mailbox_provider import MAX_REQUEST_BYTES


def _close_reader(handle):
    handle.close()


def _position(state, owner):
    """Derive only from the actual retained original chain, never caller DATA."""
    rows = state.producers
    if (not 1 <= len(rows) <= 8 or state.producer is not rows[0]
            or any(type(row) is not MailboxProducerInputs or row._state_ref() is not state
                   or row._deadline != state.deadline for row in rows)):
        raise store.Refused('actual original mailbox producer chain required')
    for index, row in enumerate(rows):
        previous = rows[index-1]._staged if index else None
        if (row._previous is not (previous._call if previous is not None else None)
                or index and (previous is None or previous._call is None)):
            raise store.Refused('same retained original mailbox predecessor required')
    for index, row in enumerate(rows):
        if row is owner:
            return index
    raise store.Refused('same original mailbox producer inputs required')


@contextmanager
def _closing(producer):
    """Close in root order; a later active owner retains every predecessor."""
    state = producer._state_ref()
    if state is None:
        yield False
        return
    state.stop.set()  # Cancel before waiting for another source inspection.
    with state.lock:
        index = _position(state, producer)
        if any(not later._finished for later in state.producers[index+1:]):
            state.close()  # Pending propagates before any predecessor retires.
            yield True
        else:
            yield False


class _MailboxProducerPending(RuntimeError):
    """Actual producer operation still borrows the original outer sources."""
    def __init__(self, owner):
        super().__init__('original mailbox producer still owns source scopes')
        self.owner = owner
        self.startup = owner._state().startup()  # Actual original root, not a reconstructed alias.

    def finish_cleanup(self):
        self.owner._state().close()


class MailboxProducerReadPending(_MailboxProducerPending):
    """Retain original reader and outer sources until active I/O returns."""


class _ReadCancellation:
    def __init__(self, owner, state):
        self.owner, self.state = owner, state

    def is_set(self):
        return self.owner._stop.is_set() or self.state.signal.is_set()


class MailboxProducerInputs(_PrivateOwner):
    """Once-prepared original input and fixed request reader, retained by root.

    Preparation reads no request. There is no raw descriptor getter, new deadline,
    Call/source-slot/lease export, runtime query, key read or execution grant.
    """
    __slots__ = ('_state_ref', '_lock', '_reader', '_file', '_prepared', '_closed',
                 '_deadline', '_primary', '_errors', '_stop', '_reading',
                 '_read_attempted', '_request', '_finished', '_staged', '_close_error', '_previous')

    def __init__(self):
        raise TypeError('original mailbox producer preparation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox producer inputs cannot be extended')

    def _state(self):
        state = self._state_ref()
        startup = state.startup() if state is not None else None
        if (state is None or startup is None or startup._sources is not state
                or self._deadline != state.deadline):
            raise store.Refused('same original mailbox producer inputs required')
        _position(state, self)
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
            if self._staged is not None and self._staged._prepared and not self._staged._closed:
                self._staged._check_files(state)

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

    @property
    def request_data(self):
        """Complete retained raw DATA, including after close; no Call or permission."""
        with self._lock:
            return self._request

    def prepare_request(self):
        """Once stage this actual retained request and selected certificate."""
        from harness_mailbox_producer_request import _prepare
        return _prepare(self)

    def retained_request(self):
        """Actual completed staging, including after close; never a new permit."""
        with self._lock:
            return self._staged if self._staged is not None and self._staged._complete else None

    def read_request(self):
        """Once read this original RBINF1 frame, accepting no bytes or cut.

        The actual caller retains and joins its reading thread. Close cancels
        without waiting under root locks, and refuses retirement while this
        scope borrows native/outer descriptors. Schema and original Call
        association remain separate; the returned raw bytes grant no use.
        """
        state = self._state()
        # Keep the actual startup alive through the complete native read scope.
        startup = state.startup()
        initial = None
        claimed = False
        try:
            with state.lock, self._lock:
                if self._read_attempted:
                    raise store.Refused('original mailbox request already claimed')
                claimed = True
                object.__setattr__(self, '_read_attempted', True)
                object.__setattr__(self, '_reading', True)  # Before checks/native I/O.
            self.check_preparation()
            frame = broker.read_frame(self._reader, MAX_REQUEST_BYTES, self._deadline,
                                      _ReadCancellation(self, state))
            with state.lock, self._lock:
                self.check_preparation()
                if state.startup() is not startup:
                    raise store.Refused('same original mailbox startup required')
                object.__setattr__(self, '_request', frame)
                return frame
        except BaseException as error:
            if not claimed:
                raise
            initial = error
            with state.lock, self._lock:
                object.__setattr__(self, '_read_attempted', True)
                if self._primary is None:
                    object.__setattr__(self, '_primary', error)
                if state.primary is None:
                    state.primary = error
                state.stop.set()
            raise
        finally:
            if claimed:
                with self._lock:
                    object.__setattr__(self, '_reading', False)
                    retire = initial is not None or self._closed
                if retire:
                    try:
                        self.close()
                    except BaseException as cleanup:
                        if initial is not None:
                            raise BaseExceptionGroup('mailbox request read and cleanup failed',
                                                     [initial, cleanup]) from None
                        raise

    def close(self):
        """Retire the one reader exactly once; preserve any original close error."""
        with _closing(self) as closed_by_root:
            if closed_by_root:
                return
            self._stop.set()
            with self._lock:
                object.__setattr__(self, '_closed', True)
                if self._reading:
                    raise MailboxProducerReadPending(self)
                if self._staged is not None:
                    try:
                        self._staged.close()
                    except _MailboxProducerPending:
                        raise
                    except BaseException as error:
                        if not any(prior is error for prior in self._errors):
                            self._errors.append(error)
                handle = self._file
                object.__setattr__(self, '_file', None)
                object.__setattr__(self, '_reader', -1)  # Never retry an ambiguously closed number.
                if handle is not None:
                    try:
                        _close_reader(handle)
                    except BaseException as error:
                        self._errors.append(error)
                object.__setattr__(self, '_finished', True)
                if self._errors:
                    if self._close_error is None:
                        object.__setattr__(self, '_close_error', self._errors[0] if len(self._errors) == 1 else
                                           BaseExceptionGroup('mailbox producer input close failures', self._errors))
                    raise self._close_error

    def __repr__(self):
        return '<MailboxProducerInputs original input/FIFO; no Call or use permit>'


def _check_previous(state, call):
    from harness_mailbox_producer_call import MailboxProducerCall
    from harness_mailbox_producer_response import MailboxProducerReply, MailboxProducerDelivery
    if type(call) is not MailboxProducerCall or call._state() is not state:
        raise store.Refused('actual original mailbox predecessor Call required')
    startup = state.startup()
    # Historical write DATA alone never grants a next request: require the
    # actual live original chain, current files/slot/cut and private owners.
    call.check_preparation()
    previous = call._staged._producer
    if (state.producers[-1] is not previous or len(state.producers) >= len(startup._root._slots)
            or len(state.producers) >= 8):
        raise store.Refused('next original mailbox request capacity unavailable')
    with call._lock:
        reply, delivery = call._response, call._response_delivery
        if (call._binding or call._publishing or call._response_active or call._delivery_active
                or type(reply) is not MailboxProducerReply or type(delivery) is not MailboxProducerDelivery
                or delivery._vm is not state.vm or delivery._fifo is not state.vm._fifos[0]):
            raise store.Refused('actual original delivered mailbox reply required')
        delivery.require_original(call, reply)
    call.check_preparation()


def _prepare_after(call):
    from harness_mailbox_coordinator import _require_invoker
    from harness_mailbox_producer_call import MailboxProducerCall
    from harness_mailbox_sources import MailboxProfileSources
    if type(call) is not MailboxProducerCall:
        raise store.Refused('actual original mailbox predecessor Call required')
    state = call._state()
    startup = state.startup()
    _require_invoker(startup, caller=True)
    return _prepare(MailboxProfileSources._alias(startup, state), _predecessor=call)


def _prepare(source, *, _predecessor=None):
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
                        ('_deadline', state.deadline), ('_primary', None), ('_errors', []),
                        ('_stop', threading.Event()), ('_reading', False),
                        ('_read_attempted', False), ('_request', None), ('_finished', False),
                        ('_staged', None), ('_close_error', None), ('_previous', _predecessor)):
        object.__setattr__(owner, name, value)
    with state.lock:
        from harness_mailbox_coordinator import _require_invoker
        _require_invoker(startup, caller=True)
        if state.first_call is not None and state.first_call.active is not threading.current_thread():
            raise store.Refused('original first-Call controller owns producer preparation')
        if _predecessor is None and state.producer is not None:
            raise store.Refused('original mailbox producer inputs already claimed')
        if _predecessor is None:
            state.producer = owner
        else:
            _check_previous(state, _predecessor)
        state.producers.append(owner)  # Before checks/open: failures remain owned too.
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
            if _predecessor is not None:
                state.stop.set()
            object.__setattr__(owner, '_primary', initial)
            object.__setattr__(owner, '_prepared', False)
            try:
                owner.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('mailbox producer preparation and cleanup failed',
                                         [initial, cleanup]) from None
            raise
