"""Original control-owned system response; no caller result or Node usage proof."""
import os
import selectors
import socket
import threading
import time

from harness_guest_reply_pipe import GuestReplyWriter
import harness_private_store as store
from harness_provider_credentials import guard
from harness_provider_receipt import CompletedResponse
from harness_system_input_capsule import SystemInputReceiver, _SystemOwner
from harness_system_response_wire import MAX_RESPONSE_BYTES, encode_metadata
from harness_system_worker_control import SystemWorkerControl
from harness_system_worker_session import SystemWorkerSession


def _check_bridge(receiver):
    channel = receiver._channel
    held = os.fstat(channel.fileno())
    if ((held.st_dev, held.st_ino) != receiver._identity
            or os.get_inheritable(channel.fileno())
            or os.get_blocking(channel.fileno()) or channel.getblocking()):
        raise store.Refused('original system response bridge required')


def _stop_bridge(receiver):
    try:
        held = os.fstat(receiver._channel.fileno())
    except (OSError, ValueError):
        return
    if (held.st_dev, held.st_ino) == receiver._identity:
        receiver._shutdown()


def prepare_response(receiver, control, *, pipe=None):
    """Claim the actual receiver once and derive its original admitted result.

    No caller result/body/scope/sequence/cut is accepted. Keep the receiver and
    control/Session sources through preparation and actual consuming cleanup.
    """
    if type(receiver) is not SystemInputReceiver:
        raise store.Refused('actual original system source receiver required')
    with receiver._response_lock:
        prior = receiver._response_attempted
        object.__setattr__(receiver, '_response_attempted', True)
    try:
        capsule = receiver._response_capsule if pipe is None else receiver._adopted_capsule
        if prior or capsule is None or type(control) is not SystemWorkerControl:
            raise store.Refused('one original system control response required')
        session, result = control._session, control._result
        if (type(session) is not SystemWorkerSession or session._capsule is not capsule
                or type(result) is not tuple or len(result) != 2
                or type(result[0]) is not CompletedResponse
                or type(session.cancel) is not threading.Event):
            raise store.Refused('actual original system response association required')
        control._check(unused=False)
        if not control._prepared.used:
            raise store.Refused('actual consumed system source call required')
        if pipe is None:
            _check_bridge(receiver)
        else:
            if type(pipe) is not GuestReplyWriter:
                raise store.Refused('actual original typed reply writer required')
            pipe.check()
        body = result[0].response_body_for(session.request)
        if not 0 < len(body) <= MAX_RESPONSE_BYTES:
            raise store.Refused('bounded admitted system source response required')
        frame = encode_metadata(capsule.scope_id, capsule.sequence, len(body)) + body
        control._check(unused=False)
        if pipe is None:
            _check_bridge(receiver)
        else:
            pipe.check()
        owner = object.__new__(SystemSourceResponse)
        for name, value in (('_receiver', receiver), ('_pipe', pipe), ('_deadline', session.deadline),
                            ('_cancel', session.cancel), ('_frame', frame), ('_lock', threading.Lock()),
                            ('_attempted', False), ('_closed', False), ('_sent', False)):
            object.__setattr__(owner, name, value)
        return owner
    except BaseException as error:
        try:
            if type(pipe) is GuestReplyWriter:
                pipe.close()
            else:
                _stop_bridge(receiver)
        except BaseException as cleanup:
            raise BaseExceptionGroup('system response preparation and stop failed', [error, cleanup]) from None
        raise


class SystemSourceResponse(_SystemOwner):
    """One admitted response send after original Session/capsule cleanup.

    Retain bounded filtered response/receiver/original Event/cut, not Session,
    control, result, credential or request owners. Fixed outer flow owns joins.
    """
    __slots__ = ('_receiver', '_pipe', '_deadline', '_cancel', '_frame', '_lock',
                 '_attempted', '_closed', '_sent')

    def __init__(self):
        raise TypeError('actual original system response factory required')

    def _check(self, cut):
        guard(cut, self._cancel)
        if self._closed:
            raise store.Refused('closed original system response')
        if self._pipe is None:
            _check_bridge(self._receiver)
        else:
            self._pipe.check()

    def send(self):
        """Consume once before checks/I/O; partial/error/cancel permits no retry."""
        with self._lock:
            prior = self._attempted
            object.__setattr__(self, '_attempted', True)
            try:
                if prior:
                    raise store.Refused('original system response already attempted')
                cut = min(self._deadline, time.monotonic()+5)
                self._check(cut)
                channel = self._receiver._channel if self._pipe is None else self._pipe._fd
                data = memoryview(self._frame)
                with selectors.DefaultSelector() as selector:
                    selector.register(channel, selectors.EVENT_WRITE)
                    while data:
                        self._check(cut)
                        if not selector.select(min(.05, max(0, cut-time.monotonic()))):
                            continue
                        self._check(cut)
                        try:
                            count = channel.send(data) if self._pipe is None else os.write(channel, data)
                        except (BlockingIOError, InterruptedError):
                            continue
                        if count <= 0:
                            raise store.Refused('original system response output closed')
                        data = data[count:]
                self._check(cut)
                if self._pipe is None:
                    channel.shutdown(socket.SHUT_WR)
                else:
                    self.close()
                object.__setattr__(self, '_sent', True)
            except BaseException as error:
                try:
                    self.close()
                except BaseException as cleanup:
                    raise BaseExceptionGroup('system response send and stop failed', [error, cleanup]) from None
                raise

    def close(self):
        if not self._closed:
            object.__setattr__(self, '_closed', True)
            if self._pipe is None:
                _stop_bridge(self._receiver)
            else:
                self._pipe.close()

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system response owner cannot be extended')

    def __repr__(self):
        return '<SystemSourceResponse private original response>'
