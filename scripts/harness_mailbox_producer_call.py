"""Original ordered mailbox slot/Call and native publication; no source grant."""
import hashlib
import selectors
import threading
import time
import weakref

from harness_guest_input_capsule import _PrivateOwner
from harness_inference_broker import strict_json
from harness_mailbox_call_wire import MailboxCallData
from harness_mailbox_producer_inputs import _MailboxProducerPending
from harness_mailbox_producer_inputs import _position, _closing
from harness_mailbox_producer_request import MailboxProducerRequest
from harness_mailbox_request_inputs import MailboxValidatedRequest
import harness_private_store as store
from harness_worker_control import write_channel_fd


class MailboxProducerCallPending(_MailboxProducerPending):
    """Keep actual binding/publisher and all original outer source scopes held."""


class MailboxProducerCall(_PrivateOwner):
    """Root-retained original slot/reply/request, never Node authority.

    The original caller owns and joins any thread it starts. Native send success
    records complete local metadata bytes only, not an original Node receive,
    fresh admission, source use, provider result or permission for another Call.
    """
    __slots__ = ('_state_ref', '_lock', '_staged', '_source_slot', '_reply_reader',
                 '_labels', '_request', '_deadline', '_binding', '_complete',
                 '_publication_attempted', '_publishing', '_published', '_closed',
                 '_finished', '_primary', '_cleanup_error', '_input_export',
                 '_response_attempted', '_response_active', '_response_cut', '_response',
                 '_delivery_attempted', '_delivery_active', '_response_delivery')

    def __init__(self):
        raise TypeError('actual original mailbox Call preparation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox producer Call cannot be extended')

    def _state(self):
        state = self._state_ref()
        startup = state.startup() if state is not None else None
        if (state is None or startup is None or startup._sources is not state
                or self._staged._state() is not state
                or self._staged._call is not self or self._deadline != state.deadline):
            raise store.Refused('same original mailbox Call/root required')
        return state

    def _check_bound(self, state):
        with self._lock:
            if (self._closed or self._request is None or self._source_slot is None
                    or self._request._call is not self._labels
                    or self._request.profile is not state.provider
                    or self._request._system is not state.system
                    or self._request.encoded != self._staged._canonical
                    or self._reply_reader is not self._source_slot._reply):
                raise store.Refused('same original mailbox Call binding required')
            startup = state.startup()
            startup._root._require_claimed_slot(self._source_slot, self._labels.sequence)
            if (self._source_slot is not startup._root._slots[_position(state, self._staged._producer)]
                    or self._labels.scope_id != state.offer.scope_id
                    or self._labels.work != self._staged._work.relative
                    or self._labels.input_sha256 != hashlib.sha256(state.vm.input.data).hexdigest()):
                raise store.Refused('actual original mailbox slot/input required')
            self._reply_reader.check()
            self._request.check(state.provider)

    def _guard(self, state):
        self._staged.check_preparation()
        startup = state.startup()
        if (self._closed or startup is None or not startup._clock_sent
                or not startup._ready_sent or startup.execution_data is None):
            raise store.Refused('original mailbox clock/Ready/execution/Call required')

    def check(self):
        state = self._state()
        with state.lock:
            if not self._complete:
                raise store.Refused('completed original mailbox Call binding required')
            self._staged.check()
            self._check_bound(state)

    def check_preparation(self):
        state = self._state()
        with state.lock:
            if not self._complete:
                raise store.Refused('completed original mailbox Call binding required')
            self._guard(state)
            self._check_bound(state)
            self._guard(state)

    @property
    def data(self):
        """Immutable untrusted Call labels, including after close; no custody."""
        return self._labels

    @property
    def published(self):
        """Completed local write DATA only; never receipt, use or next-call permission."""
        with self._lock:
            return self._published

    @property
    def private_causes(self):
        with self._lock:
            return tuple(error for error in (self._primary, self._cleanup_error) if error is not None)

    def offer_frame(self):
        """Encode no new labels: expose the actual physical request's checked DATA."""
        self.check_preparation()
        data = self._request._labels
        self.check_preparation()
        return data

    def export_inputs(self):
        """Once export eight actual original readonly sources on this slot bridge."""
        from harness_mailbox_input_export import _export
        return _export(self)

    def retained_input_export(self):
        """Actual completed local export, including after close; no peer/use proof."""
        with self._lock:
            return self._input_export if self._input_export is not None and self._input_export._published else None

    def receive_response(self):
        """Once consume this original Call's bounded protocol5 private reply."""
        from harness_mailbox_producer_response import _receive
        return _receive(self)

    def retained_response(self):
        """Actual complete reply DATA, including after close; no use permit."""
        with self._lock:
            return self._response

    def deliver_response(self):
        """Once write the exact retained reply to this original VM's guest FIFO."""
        from harness_mailbox_producer_response import _deliver
        return _deliver(self)

    def prepare_next_inputs(self):
        """Retain the next original request reader after actual reply delivery.

        No supplied ordinal, request, source owner or renewed cut. All earlier
        owners remain retained. This creates no Node admission or usage credit.
        """
        from harness_mailbox_producer_inputs import _prepare_after
        return _prepare_after(self)

    @property
    def response_delivery(self):
        """Actual completed local write binding, never guest-consumption proof."""
        with self._lock:
            return self._response_delivery

    def _remember_failure(self, state, initial):
        with state.lock:
            for owner in (self, self._staged, self._staged._producer):
                if owner._primary is None:
                    object.__setattr__(owner, '_primary', initial)
            if state.primary is None:
                state.primary = initial
            state.stop.set()

    def _failed_cleanup(self, state, initial):
        self._remember_failure(state, initial)
        try:
            state.close()
        except BaseException as cleanup:
            with self._lock:
                if self._cleanup_error is None:
                    object.__setattr__(self, '_cleanup_error', cleanup)
            raise BaseExceptionGroup('mailbox Call and root cleanup failed', [initial, cleanup]) from None

    def publish(self):
        """Once send exact derived protocol5 metadata on this original control.

        No supplied channel, frame, labels or replacement cut. Pending root
        close retains the slot/reply/native publisher and all source file scopes
        until this operation returns and its caller joins the actual thread.
        """
        state = self._state()
        startup = state.startup()  # Strong actual root through all native I/O.
        claimed, token, initial = False, object(), None
        try:
            with self._lock:
                if self._publication_attempted:
                    raise store.Refused('original mailbox Call publication already claimed')
                claimed = True
                object.__setattr__(self, '_publication_attempted', True)
                object.__setattr__(self, '_publishing', True)
            self.check_preparation()
            with startup._lock:
                startup._guard()
                if startup._publishing:
                    raise store.Refused('original mailbox publisher already active')
                object.__setattr__(startup, '_publishing', token)
            data = memoryview(self.offer_frame())
            channel = startup._control
            with selectors.DefaultSelector() as selector:
                selector.register(write_channel_fd(channel), selectors.EVENT_WRITE)
                while data:
                    self.check_preparation()
                    if not selector.select(min(.05, max(0, self._deadline - time.monotonic()))):
                        continue
                    self.check_preparation()
                    try:
                        count = channel.send(data)
                    except (BlockingIOError, InterruptedError):
                        continue
                    if count <= 0:
                        raise store.Refused('original mailbox Call publisher closed')
                    data = data[count:]
            with state.lock:
                self.check_preparation()
                with self._lock:
                    if self._closed:
                        raise store.Refused('closed original mailbox Call publisher')
                    object.__setattr__(self, '_published', True)
        except BaseException as error:
            if not claimed:
                raise
            initial = error
            self._remember_failure(state, error)
            raise
        finally:
            if claimed:
                with startup._lock:
                    if startup._publishing is token:
                        object.__setattr__(startup, '_publishing', False)
                with self._lock:
                    object.__setattr__(self, '_publishing', False)
                if initial is not None:
                    self._failed_cleanup(state, initial)

    def close(self):
        with _closing(self._staged._producer) as closed_by_root:
            if closed_by_root:
                return
            with self._lock:
                object.__setattr__(self, '_closed', True)
                if self._binding or self._publishing or self._response_active or self._delivery_active:
                    raise MailboxProducerCallPending(self)
                if self._input_export is not None:
                    try:
                        self._input_export.close()
                    except _MailboxProducerPending:
                        raise
                    except BaseException:
                        object.__setattr__(self, '_finished', True)
                        raise
                # Slot/reply/control are borrowed from actual startup, not closed here.
                object.__setattr__(self, '_finished', True)

    def __repr__(self):
        return '<MailboxProducerCall original slot/request; no Node or use permit>'


def _prepare(staged):
    if type(staged) is not MailboxProducerRequest:
        raise store.Refused('actual original mailbox request staging required')
    state = staged._state()
    startup = state.startup()
    owner = object.__new__(MailboxProducerCall)
    for name, value in (('_state_ref', weakref.ref(state)), ('_lock', threading.RLock()),
                        ('_staged', staged), ('_source_slot', None), ('_reply_reader', None),
                        ('_labels', None), ('_request', None), ('_deadline', state.deadline),
                        ('_binding', False), ('_complete', False), ('_publication_attempted', False),
                        ('_publishing', False), ('_published', False), ('_closed', False),
                        ('_finished', False), ('_primary', None), ('_cleanup_error', None), ('_input_export', None),
                        ('_response_attempted', False), ('_response_active', False),
                        ('_response_cut', None), ('_response', None), ('_delivery_attempted', False),
                        ('_delivery_active', False), ('_response_delivery', None)):
        object.__setattr__(owner, name, value)
    with state.lock:
        if staged._call is not None:
            raise store.Refused('original mailbox Call already claimed')
        try:
            object.__setattr__(staged, '_call', owner)
            object.__setattr__(owner, '_binding', True)
            owner._guard(state)
            candidate = startup._root._slots[_position(state, staged._producer)]
            slot = startup._root.claim_slot(candidate.sequence)
            if slot is not candidate:
                raise store.Refused('actual original mailbox source slot required')
            object.__setattr__(owner, '_source_slot', slot)
            object.__setattr__(owner, '_reply_reader', slot.reply_reader)
            raw = staged._canonical
            labels = MailboxCallData(state.offer.scope_id, slot.sequence, staged._work.relative,
                                     len(raw), strict_json(raw)['max_output_tokens'],
                                     hashlib.sha256(raw).hexdigest(),
                                     hashlib.sha256(state.vm.input.data).hexdigest())
            object.__setattr__(owner, '_labels', labels)
            bind = MailboxValidatedRequest.for_system_profile if state.system else MailboxValidatedRequest
            object.__setattr__(owner, '_request', bind(state.provider, raw, labels))
            owner._check_bound(state)
            owner._guard(state)
            with staged._lock:
                object.__setattr__(owner, '_complete', True)
            return owner
        except BaseException as initial:
            object.__setattr__(owner, '_binding', False)
            object.__setattr__(owner, '_complete', False)
            owner._failed_cleanup(state, initial)
            raise
        finally:
            object.__setattr__(owner, '_binding', False)
