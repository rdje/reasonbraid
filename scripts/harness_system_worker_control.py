"""Original system producer readiness/dispatch; channel labels grant no Node work."""
import json
import selectors
import threading
import time

from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_credentials import guard
from harness_provider_system import PreparedSystemCall
from harness_system_input_capsule import _SystemOwner
from harness_system_worker_session import SystemWorkerSession
from harness_worker_completion import WorkerCompletion
from harness_worker_control import (IDENTIFIER, MAX_FRAME_BYTES, prepare_channel,
                                    check_channel, write_channel_fd, is_control_channel)
from harness_worker_parent import ParentWatch


def validate_dispatch(payload, prepared, scope_id, call_id):
    """Validate system protocol2 DATA against the actual unused source call.

    Fixed original launch/channel/Node admission remain separate prerequisites.
    The consuming control below accepts no caller-supplied replacement frame.
    """
    try:
        if (type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES
                or type(prepared) is not PreparedSystemCall or prepared._source_owner is None
                or prepared.used):
            raise store.Refused('original unused system source call required')
        value = strict_json(payload)
        if (type(value) is not dict or set(value) != {
                'protocol', 'kind', 'scope_id', 'call_id', 'request_bytes', 'output_tokens', 'response_bytes'}
                or type(value['protocol']) is not int or value['protocol'] != 2
                or value['kind'] != 'system_dispatch'
                or type(value['scope_id']) is not str or value['scope_id'] != scope_id
                or type(value['call_id']) is not str or value['call_id'] != call_id
                or any(type(value[name]) is not int or value[name] <= 0
                       for name in ('request_bytes', 'output_tokens', 'response_bytes'))
                or value['request_bytes'] != prepared.request_bytes
                or value['output_tokens'] != prepared.output_limit
                or value['response_bytes'] != prepared.response_limit):
            raise store.Refused('exact original system dispatch DATA required')
        prepared.check()
    except (store.Refused, OSError, TypeError, ValueError):
        raise store.Refused('private system dispatch refused') from None


class SystemWorkerControl(_SystemOwner):
    """Borrow one actual Session/watcher/channel through single dispatch.

    This local composition authenticates no Node. The fixed outer flow retains
    sources through consuming cleanup, joins the watcher, then closes its control
    physically. Stop marks original cancellation without closing a live reader.
    """
    __slots__ = ('_channel', '_session', '_watcher', '_prepared', '_scope', '_call_id',
                 '_ready_cut', '_lock', '_ready_attempted', '_announced',
                 '_dispatch_attempted', '_result', '_completion_attempted', '_closed')

    def __init__(self, channel, session, watcher, call_id, *, ready_deadline):
        if hasattr(self, '_channel'):
            raise TypeError('system producer control cannot be reinitialized')
        if (not is_control_channel(channel) or type(session) is not SystemWorkerSession
                or type(watcher) is not ParentWatch or watcher.channel is not channel
                or watcher.cancel is not session.cancel or watcher.deadline != session.deadline
                or type(call_id) is not str or not IDENTIFIER.fullmatch(call_id)):
            raise store.Refused('actual original system Session/watcher/control required')
        for name, value in (('_channel', channel), ('_session', session), ('_watcher', watcher),
                            ('_prepared', session.call), ('_scope', session._offer.scope_id),
                            ('_call_id', call_id), ('_ready_cut', ready_deadline),
                            ('_lock', threading.RLock()), ('_ready_attempted', False),
                            ('_announced', False), ('_dispatch_attempted', False),
                            ('_result', None), ('_completion_attempted', False), ('_closed', False)):
            object.__setattr__(self, name, value)
        try:
            prepare_channel(channel)
            self._check(unused=True, ready=True)
        except BaseException:
            self.close()
            raise

    def _check(self, *, unused, ready=False):
        if (self._closed or self._watcher.channel is not self._channel
                or self._watcher.cancel is not self._session.cancel
                or self._watcher.deadline != self._session.deadline
                or self._session._call is not self._prepared
                or self._prepared._source_owner is not self._session
                or unused and self._prepared.used):
            raise store.Refused('current original system control association required')
        check_channel(self._channel)
        guard(self._session.deadline, self._watcher.cancel)
        if ready:
            guard(self._ready_cut, self._watcher.cancel)
            if self._ready_cut > self._session.deadline or self._ready_cut-time.monotonic() > 5:
                raise store.Refused('original bounded system readiness cut required')
        self._session.check()

    def announce(self):
        """Arm the sole reader before one bounded readiness send, never dispatch."""
        with self._lock:
            prior = self._ready_attempted
            object.__setattr__(self, '_ready_attempted', True)
            try:
                if prior:
                    raise store.Refused('system readiness already attempted')
                self._check(unused=True, ready=True)
                self._watcher.arm(deadline=self._ready_cut)
                value = {'protocol': 2, 'kind': 'system_ready', 'scope_id': self._scope,
                         'call_id': self._call_id, 'request_bytes': self._prepared.request_bytes,
                         'output_tokens': self._prepared.output_limit,
                         'response_bytes': self._prepared.response_limit}
                payload = json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')
                if not 0 < len(payload) <= MAX_FRAME_BYTES:
                    raise store.Refused('bounded system readiness DATA required')
                data = memoryview(len(payload).to_bytes(4, 'big') + payload)
                with selectors.DefaultSelector() as selector:
                    selector.register(write_channel_fd(self._channel), selectors.EVENT_WRITE)
                    while data:
                        self._check(unused=True, ready=True)
                        if not selector.select(min(.05, max(0, self._ready_cut-time.monotonic()))):
                            continue
                        self._check(unused=True, ready=True)
                        try:
                            count = self._channel.send(data)
                        except (BlockingIOError, InterruptedError):
                            continue
                        if count <= 0:
                            raise store.Refused('system readiness channel closed')
                        data = data[count:]
                self._check(unused=True, ready=True)
                object.__setattr__(self, '_announced', True)
            except BaseException:
                self.close()
                raise

    def dispatch(self):
        """Consume only the actual sole watcher's received frame once.

        No frame, grant, result, process, response or new deadline argument is
        accepted. Original Session context handles any pending actual child.
        """
        with self._lock:
            prior = self._dispatch_attempted
            object.__setattr__(self, '_dispatch_attempted', True)
            try:
                if prior or not self._announced or not self._watcher.available.is_set():
                    raise store.Refused('one original received system dispatch required')
                self._check(unused=True)
                validate_dispatch(self._watcher.frame, self._prepared, self._scope, self._call_id)
                self._check(unused=True)
                result = self._prepared.dispatch_completed()
                self._check(unused=False)
                object.__setattr__(self, '_result', result)
                return result
            except BaseException:
                self.close()
                raise

    def completion(self):
        """Snapshot sanitized shared completion DATA from this actual result only.

        Create while original sources are valid, publish after Session/capsule
        cleanup. Shared protocol1 counts supply no Node usage/accounting proof.
        """
        with self._lock:
            prior = self._completion_attempted
            object.__setattr__(self, '_completion_attempted', True)
            if prior or self._result is None:
                raise store.Refused('one original system completion required')
            self._check(unused=False)
            return WorkerCompletion(self._result, self._session.request, self._scope, self._call_id,
                                    lifetime=self._session.deadline, cancel=self._watcher.cancel)

    def close(self):
        if not self._closed:
            object.__setattr__(self, '_closed', True)
            self._watcher.cancel.set()

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system producer control cannot be extended')

    def __repr__(self):
        return '<SystemWorkerControl private original single dispatch>'
