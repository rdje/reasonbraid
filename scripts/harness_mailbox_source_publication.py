"""Actual retained source response publication; no Node, receipt or billing grant."""
import hashlib
import os
import selectors
import time
import weakref

from harness_guest_input_capsule import _PrivateOwner
from harness_guest_reply_pipe import GuestReplyWriter
from harness_mailbox_source_channel import _operation, _wait, _call_labels
from harness_mailbox_source_startup import MailboxSourceStartup
import harness_mailbox_source_messages as wire
from harness_provider_receipt import CompletedResponse
import harness_private_store as store
from harness_startup_rights import _raise_cleanup


class _PublicationState:
    """Actual root-retained reply, source state and immutable derived bytes."""
    __slots__ = ('_root', '_reply', '_source', '_facts', '_body', '_response',
                 '_completion', '_cut', '_complete', '_response_sent', '_completion_sent')

    def __init__(self, root, reply):
        self._root, self._reply = weakref.ref(root), reply
        self._source, self._facts = root._source_call_state, None
        self._body = self._response = self._completion = None
        self._cut = min(root.deadline, time.monotonic()+5)
        self._complete = self._response_sent = self._completion_sent = False

    def close(self):
        self._reply.close()  # Exact owned duplicate claims before close; no FD retry.


def _current(root, state, *, full=True):
    root.check_preparation()
    call = root.retained_source_call()
    if (root._publication_state is not state or state._root() is not root
            or call is None or call._state is not state._source or not call.used
            or not root._ready_sent or root._dispatch is None
            or root._dispatch.call != root.preparation_data.call
            or type(state._source._completed) is not CompletedResponse
            or root._native_active is not None):
        raise store.Refused('actual matched completed source call required')
    facts = state._source._completed
    if (state._facts is not None and state._facts is not facts
            or not facts.belongs_to(state._source._request)):
        raise store.Refused('original retained source response required')
    if full:
        call.check()
    root._guard(state._cut)
    return facts


def _prepare(root, reply):
    if type(root) is not MailboxSourceStartup:
        raise store.Refused('actual original source root required')
    with root._lock:
        if root._publication_attempted:
            raise store.Refused('source publication already prepared')
        object.__setattr__(root, '_publication_attempted', True)
        root._guard()
    try:
        with root._lock:
            root._guard()  # Cleanup may have started after the once claim.
            if type(reply) is not GuestReplyWriter:
                raise store.Refused('actual fixed-stdio reply writer required')
            state = _PublicationState(root, reply)
            object.__setattr__(root, '_publication_state', state)  # Before checks/waits.
        reply.check()
        facts = _current(root, state)
        state._facts = facts
        body = facts.response_body_for(state._source._request)
        if type(body) is not bytes or not 0 < len(body) <= wire.MAX_RESPONSE_BYTES:
            raise store.Refused('bounded original mailbox response required')
        value = {'protocol':5, 'kind':wire.RESPONSE, 'call':_call_labels(root),
                 'response_bytes':len(body), 'response_sha256':hashlib.sha256(body).hexdigest()}
        state._body, state._response = body, wire.response_frame(value)
        state._completion = wire.completed_frame({**value, 'kind':wire.COMPLETED,
            'calls':1, **facts.usage})
        _current(root, state)
        reply.check()
        with root._lock:
            root._guard(state._cut)
            state._complete = True
        return _alias(root, state)
    except BaseException as error:
        failures = [error]
        with root._lock:
            if root._failure is None:
                object.__setattr__(root, '_failure', error)
        try:
            root.close()
        except BaseException as cleanup:
            failures.append(cleanup)
        _raise_cleanup(failures)


def _check(owner, *, full=True):
    root, state = owner._root, owner._state
    if not state._complete:
        raise store.Refused('actual prepared source publication required')
    _current(root, state, full=full)
    if not state._response_sent:
        state._reply.check()


class MailboxSourcePublication(_PrivateOwner):
    """One body then completion while actual source inputs remain current.

    Sent flags report local full writes only. Parent must independently consume
    the original source/native joins before releasing key storage or accepting
    its outer outcome. Root retains even incomplete publication and pending I/O.
    """
    __slots__ = ('_root', '_state')

    def __init__(self):
        raise TypeError('actual source publication factory required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox source publication cannot be extended')

    @property
    def response_sent(self):
        return self._state._response_sent

    @property
    def completion_sent(self):
        return self._state._completion_sent

    def send_response(self):
        root, state = self._root, self._state
        with _operation(root, '_response_attempted', writing=True):
            _check(self)
            with selectors.DefaultSelector() as selector:
                selector.register(state._reply._fd, selectors.EVENT_WRITE)
                for part in (state._response, state._body):
                    remaining = memoryview(part)
                    while remaining:
                        _check(self, full=False)
                        _wait(root, selector, state._cut)
                        _check(self, full=False)
                        try:
                            count = os.write(state._reply._fd, remaining)
                        except (BlockingIOError, InterruptedError):
                            continue
                        if count <= 0:
                            raise store.Refused('original source reply publisher closed')
                        remaining = remaining[count:]
            _check(self)
            with root._lock:
                root._guard(state._cut)
                state.close()
                state._response_sent = True

    def send_completion(self):
        root, state = self._root, self._state
        with _operation(root, '_completion_attempted', writing=True):
            _check(self)
            if not state._response_sent:
                raise store.Refused('actual full response publication required first')
            remaining = memoryview(state._completion)
            with selectors.DefaultSelector() as selector:
                selector.register(root._control.write_fileno(), selectors.EVENT_WRITE)
                while remaining:
                    _check(self, full=False)
                    _wait(root, selector, state._cut)
                    _check(self, full=False)
                    try:
                        count = root._control.send(remaining)
                    except (BlockingIOError, InterruptedError):
                        continue
                    if count <= 0:
                        raise store.Refused('original source completion publisher closed')
                    remaining = remaining[count:]
            _check(self)
            with root._lock:
                root._guard(state._cut)
                state._completion_sent = True

    def __repr__(self):
        return '<MailboxSourcePublication private once body/completion; no grant>'


def _alias(root, state):
    owner = object.__new__(MailboxSourcePublication)
    object.__setattr__(owner, '_root', root)
    object.__setattr__(owner, '_state', state)
    return owner
