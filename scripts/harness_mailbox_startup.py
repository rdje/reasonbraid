"""Original mailbox input over fixed native pipes; no Node or launch authority.

The fixed caller supplies quiescent startup before any reader or runtime. The
shared serial owner is physical descriptor transport only. No task input or
ordinary Node budget/root is constructed from mailbox data.
"""
import threading
import time

from harness_fixture_worker import _read
from harness_guest_input_capsule import _PrivateOwner
from harness_inference_broker import strict_json
import harness_mailbox_input_wire as input_wire
from harness_mailbox_startup_wire import parse_selected_preparation
import harness_private_store as store
from harness_serial_startup import SerialStartup


class MailboxStartupCleanupPending(RuntimeError):
    """Keep the actual input/pipe owner until its reader and cleanup end."""
    def __init__(self, owner, causes=()):
        super().__init__('original mailbox startup cleanup remains owned')
        self.owner = owner
        self.causes = tuple(causes)

    def finish_cleanup(self):
        self.owner.finish()


class MailboxStartup(_PrivateOwner):
    """Retain actual startup pipes and once-received complete mailbox DATA.

    close stops new I/O and leaves every descriptor held. An active operation
    ends through its original cut/cancellation/EOF; finish requires its return.
    File-preparation Ready is DATA, with no Call, worker or execution grant.
    Python-local types authenticate no original Node or spending permission.
    """
    __slots__ = ('_root', '_control', '_lock', '_attempted', '_receiving',
                 '_stopped', '_finished', '_offer', '_input', '_deadline',
                 '_sources', '_cleanup_errors', '_publishing', '_clock_attempted',
                 '_clock_sent', '_ready_attempted', '_ready_sent', '_wait_attempted',
                 '_execution', '_parent', '_coordinator',
                 '__weakref__')

    def __init__(self):
        raise TypeError('actual fixed mailbox startup required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox startup cannot be extended')

    @classmethod
    def from_stdio(cls):
        # Allocate local bookkeeping before the native factory adopts any FD.
        owner = object.__new__(cls)
        for name, value in (('_root', None), ('_control', None),
                            ('_lock', threading.RLock()), ('_attempted', False),
                            ('_receiving', False), ('_stopped', False),
                            ('_finished', False), ('_offer', None), ('_input', None),
                            ('_deadline', None), ('_sources', None), ('_cleanup_errors', []),
                            ('_publishing', False), ('_clock_attempted', False), ('_clock_sent', False),
                            ('_ready_attempted', False), ('_ready_sent', False), ('_wait_attempted', False),
                            ('_execution', None), ('_parent', None), ('_coordinator', None)):
            object.__setattr__(owner, name, value)
        root = SerialStartup.from_stdio()
        object.__setattr__(owner, '_root', root)
        object.__setattr__(owner, '_deadline', root.startup_started + 5)
        try:
            # Retire the shared owner's generic preparation path once. All
            # subsequent input is mailbox-specific, with its own complete bound.
            object.__setattr__(owner, '_control', root._claim_preparation())
        except BaseException as initial:
            try:
                owner.finish()
            except BaseException as cleanup:
                raise MailboxStartupCleanupPending(owner, (initial, cleanup)) from initial
            raise
        return owner

    @property
    def startup_started(self):
        return self._root.startup_started

    @property
    def deadline(self):
        return self._deadline

    @property
    def offer(self):
        """Untrusted preparation labels, available for inspection after close."""
        if self._offer is None:
            raise store.Refused('mailbox preparation data not received')
        return self._offer

    @property
    def input(self):
        """Complete immutable DATA only; no current permission or source proof."""
        if self._input is None:
            raise store.Refused('complete mailbox startup input not received')
        return self._input

    def _guard(self):
        with self._lock:
            if self._stopped or self._finished or self._root is None:
                raise store.Refused('closed original mailbox startup')
            self._root.check()
            if time.monotonic() >= self._deadline:
                raise store.Refused('original mailbox startup cut expired')

    def _frame(self):
        self._guard()
        size = int.from_bytes(_read(self._control, 4, self._deadline), 'big')
        if not 1 <= size <= input_wire.MAX_FRAME_BYTES:
            raise store.Refused('bounded original mailbox frame required')
        payload = _read(self._control, size, self._deadline)
        self._guard()
        return payload, size.to_bytes(4, 'big')

    def receive_input(self):
        """Read once from this original pipe; accept no supplied bytes or cut.

        Failed or canceled receive never resets its claim. No partial input is
        published. The pure complete reader judges every record before return.
        """
        with self._lock:
            if self._attempted:
                raise store.Refused('original mailbox receive already attempted')
            object.__setattr__(self, '_attempted', True)
            self._guard()
            object.__setattr__(self, '_receiving', True)
        try:
            payload, _ = self._frame()
            offer = parse_selected_preparation(payload)
            object.__setattr__(self, '_offer', offer)
            # Anchor once to the original child origin, before bootstrap waits;
            # never start a replacement timer when a delayed frame arrives.
            object.__setattr__(self, '_deadline',
                               self.startup_started + offer.startup_lifetime_ms / 1000)
            self._guard()
            records = bytearray()
            for _ in range(input_wire.MAX_RECORDS):
                payload, prefix = self._frame()
                if len(records) + 4 + len(payload) > input_wire.MAX_STREAM_BYTES:
                    raise store.Refused('bounded complete mailbox input required')
                records.extend(prefix)
                records.extend(payload)
                row = strict_json(payload)
                # These labels only locate a possible end, never validate an
                # input. The complete shared decoder below owns that judgement.
                if (type(row) is not dict or type(row.get('offset')) is not int
                        or type(row.get('total_bytes')) is not int
                        or not 1 <= row['total_bytes'] <= input_wire.MAX_MAILBOX_BYTES
                        or type(row.get('data_hex')) is not str
                        or len(row['data_hex']) > 2 * input_wire.CHUNK_BYTES):
                    raise store.Refused('bounded mailbox input extent required')
                if row['offset'] + len(row['data_hex']) // 2 >= row['total_bytes']:
                    data = input_wire.decode_input_frames(offer.scope_id, bytes(records))
                    with self._lock:
                        self._guard()
                        object.__setattr__(self, '_input', data)
                    return
            raise store.Refused('complete finite mailbox input required')
        except BaseException:
            self.close()
            raise
        finally:
            with self._lock:
                object.__setattr__(self, '_receiving', False)

    def check_preparation(self):
        self._guard()
        if self._offer is None or self._input is None:
            raise store.Refused('complete original mailbox preparation required')
        self._guard()

    def announce_clock(self):
        """Once publish the fixed mailbox preface before receiving any input."""
        from harness_mailbox_startup_channel import _announce_clock
        _announce_clock(self)

    def announce_readiness(self):
        """Once publish actual original file-preparation DATA, never a grant."""
        from harness_mailbox_startup_channel import _announce_readiness
        _announce_readiness(self)

    def wait_preparation_end(self):
        """Once wait for parent EOF; any further data refuses execution."""
        from harness_mailbox_startup_channel import _wait_preparation_end
        return _wait_preparation_end(self)

    def receive_execution(self):
        """Once read the original post-Ready publication, or return None on EOF.

        This shares the sole reader claim with the EOF-only preparation wait.
        Matched immutable labels remain DATA, never Node/source/spend permission.
        No supplied bytes, channel, replacement cut or callback is accepted.
        """
        from harness_mailbox_startup_channel import _receive_execution
        return _receive_execution(self)

    @property
    def execution_data(self):
        """Retained matched DATA, including after close; no current-use proof."""
        return self._execution

    def is_set(self):
        """Logical cancellation observation only, never new-use permission."""
        with self._lock:
            return self._stopped or self._finished

    def start_parent_watch(self):
        """Once start the retained fixed parent reader after actual Execute."""
        from harness_mailbox_coordinator import _require_invoker
        _require_invoker(self)
        from harness_mailbox_parent import _start
        return _start(self)

    def retained_parent_watch(self):
        """Actual failed/active/joined parent custody, never a new work permit."""
        from harness_mailbox_parent import _alias
        with self._lock:
            return _alias(self, self._parent) if self._parent is not None else None

    def run_coordinator(self):
        """Once run fixed original watcher/first Call/publication/cleanup, no args."""
        from harness_mailbox_coordinator import _run
        return _run(self)

    def retained_coordinator(self):
        """Actual pending/failed/retired coordinator, never a new execution route."""
        from harness_mailbox_coordinator import _alias
        with self._lock:
            return _alias(self, self._coordinator) if self._coordinator is not None else None

    def _claim_profile_sources(self, state):
        from harness_mailbox_sources import _ProfileSources
        with self._lock:
            if (type(state) is not _ProfileSources or state.startup() is not self
                    or self._sources is not None):
                raise store.Refused('original mailbox profile sources already claimed or foreign')
            object.__setattr__(self, '_sources', state)
            self.check_preparation()

    def retained_profile_sources(self):
        """Alias only actual retained state, including failed/pending cleanup.

        No data, identifier or phase can construct absent source custody.
        """
        from harness_mailbox_sources import MailboxProfileSources
        with self._lock:
            if self._sources is None:
                return None
            return MailboxProfileSources._alias(self, self._sources)

    def close(self):
        with self._lock:
            object.__setattr__(self, '_stopped', True)

    def finish(self):
        """After actual I/O ends, consume the shared FD owner's cleanup.

        A pending read/publish or retained source scope keeps all imports alive.
        Repeated finish delegates to the once-claimed close ledger and keeps
        original close errors visible, never retries a native close.
        """
        with self._lock:
            self.close()
            if self._coordinator is not None:
                from harness_mailbox_coordinator import _require_retired, MailboxCoordinatorPending
                try:
                    _require_retired(self)
                except MailboxCoordinatorPending:
                    raise MailboxStartupCleanupPending(self) from None
            if (self._receiving or self._publishing
                    or self._parent is not None and not self._parent.retired
                    or self._sources is not None and not self._sources.finished):
                raise MailboxStartupCleanupPending(self)
            if not self._finished and self._root is not None:
                try:
                    self._root.finish()
                except BaseException as error:
                    self._cleanup_errors.append(error)
            object.__setattr__(self, '_finished', True)
            if self._sources is not None:
                for error in self._sources.errors:
                    if not any(prior is error for prior in self._cleanup_errors):
                        self._cleanup_errors.append(error)
            if self._cleanup_errors:
                raise MailboxStartupCleanupPending(self, self._cleanup_errors)

    def __repr__(self):
        return '<MailboxStartup original pipe/input custody; no Node permit>'
