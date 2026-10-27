"""Original received-source response owner; no usage, Node or VM outcome proof."""
import json
import os
import selectors
import socket
import threading
import time
from harness_guest_reply_pipe import GuestReplyWriter

from harness_guest_input_capsule import _PrivateOwner, GuestInputReceiver
import harness_private_store as store
from harness_provider_credentials import guard
from harness_provider_receipt import CompletedResponse
from harness_provider_response import MAX_RESPONSE_BYTES
from harness_worker_control import MAX_FRAME_BYTES


def _check_bridge(receiver):
    channel = receiver._channel
    held = os.fstat(channel.fileno())
    if ((held.st_dev,held.st_ino) != receiver._identity
            or os.get_inheritable(channel.fileno())
            or os.get_blocking(channel.fileno()) or channel.getblocking()):
        raise store.Refused('original response bridge required')


def _stop_bridge(receiver):
    try:
        held = os.fstat(receiver._channel.fileno())
    except (OSError,ValueError):
        return
    if (held.st_dev,held.st_ino) == receiver._identity:
        receiver._shutdown()  # never shut down an unrelated reused descriptor


def _prepare_response(receiver, session, result, *, pipe=None):
    from harness_worker_session import FixtureWorkerSession
    if type(receiver) is not GuestInputReceiver:
        raise store.Refused('original source receiver required')
    prior = receiver._response_attempted
    object.__setattr__(receiver,'_response_attempted',True)
    try:
        capsule = receiver._response_capsule if pipe is None else receiver._adopted_capsule
        if (prior or capsule is None or type(session) is not FixtureWorkerSession
                or session._input_capsule is not capsule
                or type(session.cancel) is not threading.Event
                or type(result) is not tuple or len(result) != 2
                or type(result[0]) is not CompletedResponse):
            raise store.Refused('one original protected source response required')
        if pipe is not None:
            if type(pipe) is not GuestReplyWriter:
                raise store.Refused('original typed reply writer required')
            pipe.check()
        else:
            _check_bridge(receiver)
        session.check()
        if not session.call.used:
            raise store.Refused('original consumed producer call required')
        body = result[0].response_body_for(session.request)
        if not 0 < len(body) <= MAX_RESPONSE_BYTES:
            raise store.Refused('bounded original completed response required')
        metadata = json.dumps({'protocol':2,'kind':'guest_source_response',
            'scope_id':capsule.scope_id,'sequence':capsule.sequence,
            'response_bytes':len(body)},separators=(',',':'),allow_nan=False).encode('ascii')
        if not 0 < len(metadata) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded original response metadata required')
        session.check()
        if pipe is not None: pipe.check()
        else: _check_bridge(receiver)
        owner = object.__new__(GuestSourceResponse)
        for name,value in (('_receiver',receiver),('_pipe',pipe),('_deadline',session.deadline),
                           ('_cancel',session.cancel),('_frame',len(metadata).to_bytes(4,'big')+metadata+body),
                           ('_lock',threading.Lock()),('_attempted',False),
                           ('_closed',False),('_sent',False)):
            object.__setattr__(owner,name,value)
        return owner
    except BaseException as error:
        try:
            if type(pipe) is GuestReplyWriter: pipe.close()
            else: _stop_bridge(receiver)
        except BaseException as cleanup:
            raise BaseExceptionGroup('source response preparation and stop failed',[error,cleanup]) from None
        raise


class GuestSourceResponse(_PrivateOwner):
    """One original response send after caller-owned protected input cleanup.

    Constructed only by the actual response-capable receiver and bound session.
    Retains admitted bytes, receiver and original Event/cut, no key or Session.
    """
    __slots__ = ('_receiver','_pipe','_deadline','_cancel','_frame','_lock',
                 '_attempted','_closed','_sent')

    def __init__(self):
        raise TypeError('original source response factory required')

    def _check(self,cut):
        guard(cut,self._cancel)
        if self._closed:
            raise store.Refused('closed original source response')
        if self._pipe is not None: self._pipe.check()
        else: _check_bridge(self._receiver)

    def send(self):
        """Consume once before I/O; full-send state grants no peer receipt.

        The fixed owner invokes this after Session/capsule cleanup. Cancellation,
        partial send or failure never permits retry. Original stdio/socket stays
        physically held; the owned pipe duplicate closes exactly once.
        """
        with self._lock:
            prior = self._attempted
            object.__setattr__(self,'_attempted',True)
            try:
                if prior:
                    raise store.Refused('original source response already attempted')
                cut = min(self._deadline,time.monotonic()+5)
                self._check(cut)
                channel = self._receiver._channel if self._pipe is None else self._pipe._fd
                data = memoryview(self._frame)
                with selectors.DefaultSelector() as selector:
                    selector.register(channel,selectors.EVENT_WRITE)
                    while data:
                        self._check(cut)
                        if not selector.select(min(max(0,cut-time.monotonic()),0.05)):
                            continue
                        self._check(cut)
                        try:
                            count = channel.send(data) if self._pipe is None else os.write(channel,data)
                        except (BlockingIOError,InterruptedError):
                            continue
                        if count <= 0:
                            raise store.Refused('original response bridge closed')
                        data = data[count:]
                self._check(cut)
                if self._pipe is None: channel.shutdown(socket.SHUT_WR)
                else: self.close()  # stdio2 stays held until the fixed process exits
                object.__setattr__(self,'_sent',True)
            except BaseException as error:
                try:
                    self.close()
                except BaseException as cleanup:
                    raise BaseExceptionGroup('source response send and stop failed',[error,cleanup]) from None
                raise

    def close(self):
        if not self._closed:
            object.__setattr__(self,'_closed',True)
            if self._pipe is not None: self._pipe.close()
            else: _stop_bridge(self._receiver)

    def __init_subclass__(cls,**kwargs):
        raise TypeError('source response owner cannot be extended')

    def __repr__(self):
        return '<GuestSourceResponse private original response owner>'
