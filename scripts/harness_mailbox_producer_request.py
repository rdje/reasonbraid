"""Stage an actual original mailbox request/certificate; no Call or source-use grant."""
from contextlib import ExitStack
import os
import threading
import uuid
import weakref

from harness_guest_input_capsule import _PrivateOwner
import harness_inference_broker as broker
from harness_mailbox_producer_inputs import MailboxProducerInputs, _MailboxProducerPending, _closing
from harness_mailbox_provider import MODEL, MAX_REQUEST_BYTES, validate_mailbox_body
import harness_private_store as store
from harness_provider_credentials import InputLimits
from harness_provider_fixture import HeldBytes
from harness_runtime_profile import relative_path


class MailboxProducerStagePending(_MailboxProducerPending):
    """Actual staging has not returned; keep all original file scopes held."""


def _encode(state, frame):
    state.provider.check()

    def validate(body):
        if state.system:
            body['model'] = state.provider.settings.model
        validate_mailbox_body(body, state.vm.input.data)

    # The fixed guest sends the probe model; only the held system profile can
    # choose the provider model after the original guest envelope is checked.
    return broker._safe_body(frame, InputLimits(MODEL), _validate=validate)


def _fresh_work(state, owner):
    for _ in range(8):
        owner._guard(state)
        attempts = state.provider.attempts
        name = 'mailbox-call-' + uuid.uuid4().hex
        relative_path(attempts.relative + '/' + name)
        try:
            os.mkdir(name, 0o700, dir_fd=attempts.fd)
        except FileExistsError:
            continue  # Never adopt, modify or delete an earlier attempt.
        return attempts.walk(name, private=True)
    raise store.Refused('fresh exclusive mailbox request work unavailable')


class MailboxProducerRequest(_PrivateOwner):
    """Root-retained private request and selected-certificate file guards.

    Canonical bytes and work paths are DATA. The actual original Call controller
    later binds its slot/sequence and constructs the physical Call-bound request;
    this owner reads no key and grants no publication, source use or execution.
    """
    __slots__ = ('_state_ref', '_lock', '_stack', '_profile', '_frame', '_canonical',
                 '_work', '_body', '_certificate', '_deadline', '_preparing',
                 '_prepared', '_complete', '_closed', '_finished', '_primary', '_errors', '_call', '_close_error', '_producer')

    def __init__(self):
        raise TypeError('original retained mailbox request preparation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox producer request cannot be extended')

    def _state(self):
        state = self._state_ref()
        startup = state.startup() if state is not None else None
        if (state is None or startup is None or startup._sources is not state
                or self._producer._state() is not state or self._producer._staged is not self
                or self._profile is not state.provider or self._deadline != state.deadline):
            raise store.Refused('same original mailbox request sources required')
        return state

    def _guard(self, state):
        self._producer.check_preparation()
        if self._closed:
            raise store.Refused('closed original mailbox request staging')

    def _check_files(self, state):
        with self._lock:
            if not self._prepared or self._closed:
                raise store.Refused('incomplete or closed mailbox request staging')
            if (self._frame is not self._producer._request
                    or self._canonical != _encode(state, self._frame)
                    or self._body.work is not self._work
                    or self._body.expected != self._canonical
                    or not self._work.relative.startswith(state.provider.attempts.relative + '/')
                    or not self._work.still_named_by(state.provider.root)):
                raise store.Refused('same original staged mailbox request required')
            self._body.check()
            if not state.system:
                if (self._certificate.work is not self._work
                        or self._certificate.expected != state.certificate.expected):
                    raise store.Refused('same original staged mailbox certificate required')
                state.certificate.check()
                self._certificate.check()
            if self._call is not None and self._call._request is not None and not self._call._closed:
                self._call._check_bound(state)

    def prepare_call(self):
        """Bind this actual original slot/Call; no supplied labels or send."""
        from harness_mailbox_producer_call import _prepare
        return _prepare(self)

    def retained_call(self):
        """Actual completed Call binding, including after close; no new permit."""
        with self._lock:
            return self._call if self._call is not None and self._call._complete else None

    def check(self):
        """Actual held file inspection after cancellation, never new permission."""
        state = self._state()
        with state.lock:
            if not self._complete:
                raise store.Refused('completed original mailbox request staging required')
            self._producer.check()
            self._check_files(state)

    def check_preparation(self):
        state = self._state()
        with state.lock:
            if not self._complete:
                raise store.Refused('completed original mailbox request staging required')
            self._guard(state)
            self._check_files(state)
            self._guard(state)

    @property
    def deadline(self):
        return self._deadline

    @property
    def canonical_data(self):
        """Completed canonical body DATA, inspectable after close."""
        return self._canonical if self._complete else None

    @property
    def work_relative(self):
        """Retained path DATA only, including after close."""
        return self._work.relative if self._work is not None else None

    @property
    def private_causes(self):
        with self._lock:
            return tuple(([self._primary] if self._primary is not None else []) + self._errors)

    def close(self):
        with _closing(self._producer) as closed_by_root:
            if closed_by_root:
                return
            with self._lock:
                object.__setattr__(self, '_closed', True)
                if self._preparing:
                    raise MailboxProducerStagePending(self)
                if self._call is not None:
                    try:
                        self._call.close()  # Active borrowed slot/control keeps all outer files held.
                    except _MailboxProducerPending:
                        raise
                    except BaseException as error:
                        if not any(prior is error for prior in self._errors):
                            self._errors.append(error)
                if not self._finished:
                    try:
                        self._stack.close()
                    except BaseException as error:
                        self._errors.append(error)
                    object.__setattr__(self, '_finished', True)
                if self._errors:
                    if self._close_error is None:
                        object.__setattr__(self, '_close_error', self._errors[0] if len(self._errors) == 1 else
                                           BaseExceptionGroup('mailbox request staging close failures', self._errors))
                    raise self._close_error

    def __repr__(self):
        return '<MailboxProducerRequest original private files; no Call or use permit>'


def _prepare(producer):
    if type(producer) is not MailboxProducerInputs:
        raise store.Refused('original mailbox producer inputs required')
    state = producer._state()
    startup = state.startup()  # Keep actual imports/root alive through native staging.
    owner = object.__new__(MailboxProducerRequest)
    for name, value in (('_state_ref', weakref.ref(state)), ('_lock', threading.RLock()),
                        ('_stack', ExitStack()), ('_profile', state.provider), ('_frame', None),
                        ('_canonical', None), ('_work', None), ('_body', None), ('_certificate', None),
                        ('_deadline', state.deadline), ('_preparing', False), ('_prepared', False), ('_complete', False),
                        ('_closed', False), ('_finished', False), ('_primary', None), ('_errors', []), ('_call', None),
                        ('_close_error', None), ('_producer', producer)):
        object.__setattr__(owner, name, value)
    with state.lock:
        if producer._staged is not None:
            raise store.Refused('original mailbox request staging already claimed')
        try:
            object.__setattr__(producer, '_staged', owner)  # Retain failures before validation/I/O.
            object.__setattr__(owner, '_preparing', True)
            owner._guard(state)
            if producer._reading or producer._request is None:
                raise store.Refused('complete original mailbox request frame required')
            object.__setattr__(owner, '_frame', producer._request)
            object.__setattr__(owner, '_canonical', _encode(state, owner._frame))
            owner._guard(state)  # Exact typed/full input before new work or key I/O.
            object.__setattr__(owner, '_work', owner._stack.enter_context(_fresh_work(state, owner)))
            owner._guard(state)
            owner._work.create_file('request.json', owner._canonical, maximum=MAX_REQUEST_BYTES)
            object.__setattr__(owner, '_body', owner._stack.enter_context(HeldBytes(
                owner._work, 'request.json', owner._canonical, maximum=MAX_REQUEST_BYTES)))
            owner._guard(state)
            if not state.system:
                state.certificate.check()
                certificate = state.certificate.expected
                owner._work.create_file('certificate.pem', certificate, maximum=4096)
                object.__setattr__(owner, '_certificate', owner._stack.enter_context(HeldBytes(
                    owner._work, 'certificate.pem', certificate, maximum=4096)))
            owner._guard(state)
            object.__setattr__(owner, '_prepared', True)
            owner._check_files(state)
            owner._guard(state)
            if state.startup() is not startup:
                raise store.Refused('same original mailbox request startup required')
            with producer._lock:
                object.__setattr__(owner, '_complete', True)
            return owner
        except BaseException as initial:
            object.__setattr__(owner, '_primary', initial)
            if producer._primary is None:
                object.__setattr__(producer, '_primary', initial)
            if state.primary is None:
                state.primary = initial
            object.__setattr__(owner, '_prepared', False)
            object.__setattr__(owner, '_complete', False)
            object.__setattr__(owner, '_preparing', False)
            try:
                state.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('mailbox request staging and cleanup failed',
                                         [initial, cleanup]) from None
            raise
        finally:
            object.__setattr__(owner, '_preparing', False)
