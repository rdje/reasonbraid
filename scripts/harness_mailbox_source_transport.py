"""Fixed source-bound mailbox call; actual inputs, no Node grant."""
import copy
import threading
import time
import weakref

from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_request_inputs import MailboxValidatedRequest
from harness_mailbox_source_credential import MailboxSourceCredential, _HeaderState, _alias as credential_alias
from harness_mailbox_source_stdin import _prepare as prepare_stdin, _native_use
from harness_mailbox_transport import OUTPUT_BYTES, _admit
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as transport
from harness_provider_receipt import CompletedResponse
from harness_provider_response import AcceptedStream


class _SourceCallState:
    """Root-retained actual guards; no public-call alias/root/job backreference."""
    __slots__ = ('_root', '_credential', '_runtime', '_source', '_request', '_lock',
                 '_complete', '_used', '_errors', '_process', '_capture', '_completed')
    _timeout = 6

    def __init__(self, credential, runtime):
        self._root, self._credential = weakref.ref(credential._startup), credential._state
        self._runtime, self._source = runtime, None
        self._request = credential._state._inputs[-1]
        self._lock, self._complete, self._used = threading.RLock(), False, False
        self._errors, self._process, self._capture = [], None, []
        self._completed = None

    def invocation(self, *, complete=True):
        root = self._root()
        if root is None or root._source_call_state is not self or complete and not self._complete:
            raise store.Refused('actual completed mailbox source call required')
        with self._credential._lock:
            self._credential.check()
            request = self._credential._inputs[-1]
            if type(request) is not MailboxValidatedRequest or request is not self._request:
                raise store.Refused('actual original mailbox source request required')
            invocation = self._invocation(root)
        if complete:
            if self._source is None or self._source is not root._stdin_state:
                raise store.Refused('original mailbox native stdin required')
            self._source.check()
        root._guard()
        return invocation

    def _invocation(self, root):
        _capsule, profile, work, body, ca, _request = self._credential._inputs
        if (type(self._runtime) is not transport.FixtureRuntime
                or profile.settings.endpoint != transport.ENDPOINT
                or not self._credential._value.startswith(b'synthetic-')
                or not ca.expected.startswith(b'-----BEGIN CERTIFICATE-----')):
            raise store.Refused('actual fixed synthetic source inputs required')
        self._runtime.check()
        body.rewind()
        ca.rewind()
        arguments = transport.arguments(self._runtime, root.preparation_data.fixture_port, body, ca)
        return arguments, work, (body.fd, ca.fd)


def _prepare_call(credential, runtime, state_type):
    root = credential._startup
    with root._lock:
        if root._source_call_attempted:
            raise store.Refused('mailbox source call already attempted')
        object.__setattr__(root, '_source_call_attempted', True)
        root._guard()
        state = state_type(credential, runtime)
        object.__setattr__(root, '_source_call_state', state)
    try:
        credential.check()
        state.invocation(complete=False)
        state._source = prepare_stdin(credential)  # Root owns it before I/O.
        state.invocation(complete=False)
        state._source.check()
        with root._lock:
            root._guard(min(root.deadline, root.startup_started+5))
            state._complete = True
        return _alias(root, state, credential)
    except BaseException as error:
        state._errors.append(error)
        with root._lock:
            if root._failure is None:
                object.__setattr__(root, '_failure', error)
        raise


class MailboxPreparedSourceCall(_PrivateOwner):
    """One fixed call from actual source inputs; no data/FD selectors.

    The original root retains incomplete factories and actual native cleanup.
    Runtime qualification, original Node/source/key/cut binding and a fresh grant
    remain distinct requirements. This class does not accept a process/result.
    """
    __slots__ = ('_root', '_state', '_credential')

    def __init__(self):
        raise TypeError('actual mailbox source-call factory required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox source call cannot be extended')

    @classmethod
    def from_credential(cls, credential, runtime):
        if (type(credential) is not MailboxSourceCredential
                or type(credential._state) is not _HeaderState
                or type(runtime) is not transport.FixtureRuntime):
            raise store.Refused('actual source credential and fixed runtime required')
        return _prepare_call(credential, runtime, _SourceCallState)

    def check(self):
        if self._root._source_call_state is not self._state or self._credential._state is not self._state._credential:
            raise store.Refused('original mailbox source-call association required')
        self._credential.check()
        self._state.invocation()

    @property
    def used(self):
        with self._state._lock:
            return self._state._used

    @property
    def private_causes(self):
        return tuple(self._state._errors)

    @property
    def process_data(self):
        """Retained actual engine observation DATA, never a supplied proof."""
        return copy.deepcopy(self._state._process)

    def dispatch_completed(self):
        state, root = self._state, self._root
        with state._lock:
            if state._used:
                raise store.Refused('mailbox source call already consumed')
            state._used = True
        try:
            self.check()
            arguments, work, pass_fds = state.invocation()
            cut = min(root.deadline, time.monotonic()+state._timeout)
            limits = monitor.Limits(2, 128*1024*1024, cut, output_bytes=OUTPUT_BYTES)
            with _native_use(state._source):
                stdout, stderr, process = monitor._run(arguments, work, limits,
                    strength='monitored', accounting_scope='trusted-direct-process', cancel=root._cancel,
                    _pass_fds=pass_fds, _stdin_source=state._source, _admission=_admit,
                    _before_spawn=self.check, _errors=state._errors, _capture=state._capture)
            state._process = process  # Retain actual DATA before post-checks.
            self.check()
            completed = CompletedResponse(AcceptedStream(self._credential, stdout, stderr, process), self._credential)
            self.check()
            with state._lock:
                state._completed = completed  # Retain actual facts before any publication.
            return completed
        except BaseException as error:
            if state._process is None and state._capture:
                state._process = state._capture[-1][2]
            if not any(prior is error for prior in state._errors):
                state._errors.append(error)
            raise

    def __repr__(self):
        return '<MailboxPreparedSourceCall private once TLS; no Node grant>'


def _alias(root, state, credential=None):
    owner = object.__new__(MailboxPreparedSourceCall)
    object.__setattr__(owner, '_root', root)
    object.__setattr__(owner, '_state', state)
    object.__setattr__(owner, '_credential', credential if credential is not None else credential_alias(root, state._credential))
    return owner
