"""Bounded data from the original Call's reply pipe; no outcome authority."""

import os
import selectors
import time

from harness_guest_input_capsule import _PrivateOwner
from harness_guest_reply_pipe import GuestReplyReader
from harness_inference_broker import strict_json, Refused as InvalidJSON
import harness_private_store as store
from harness_provider_credentials import guard
from harness_provider_response import MAX_RESPONSE_BYTES
from harness_worker_control import MAX_FRAME_BYTES


class GuestCallReply(_PrivateOwner):
    """Immutable transport bytes, inspectable only for their exact original Call.

    Identity matching remains data access after expiry/closure, not a fresh work
    permit. The later guest writer must check its actual Session/Event/cut.
    """
    __slots__ = ('_call', '_body')

    def __init__(self):
        raise TypeError('original Call reply receipt required')

    def body_for(self, call):
        if call is not self._call:
            raise store.Refused('reply belongs to its exact original Call')
        return self._body

    def __init_subclass__(cls, **kwargs):
        raise TypeError('original Call reply cannot be extended')

    def __repr__(self):
        return '<GuestCallReply private original transport data>'


def _body_length(metadata, call):
    try:
        value = strict_json(metadata)
    except InvalidJSON:
        raise store.Refused('invalid original reply metadata') from None
    if (type(value) is not dict or set(value) != {
            'protocol', 'kind', 'scope_id', 'sequence', 'response_bytes'}
            or type(value['protocol']) is not int or value['protocol'] != 2
            or value['kind'] != 'guest_source_response'
            or type(value['scope_id']) is not str
            or value['scope_id'] != call._inputs.offer.guest.scope_id
            or type(value['sequence']) is not int or value['sequence'] != call._sequence
            or type(value['response_bytes']) is not int
            or not 0 < value['response_bytes'] <= min(
                MAX_RESPONSE_BYTES, call._inputs.offer.provider.maximum.response_bytes)):
        raise store.Refused('bounded exact original Call reply required')
    return value['response_bytes']


def receive_response(call):
    from harness_guest_broker_call import GuestBrokerCall
    if type(call) is not GuestBrokerCall:
        raise store.Refused('original broker Call required')
    reader = call._reply_reader
    with call._lock:
        prior = call._response_attempted
        object.__setattr__(call, '_response_attempted', True)
        try:
            if prior or type(reader) is not GuestReplyReader:
                raise store.Refused('one original typed reply receipt required')
            with reader._lock:
                used = reader._receipt_attempted
                object.__setattr__(reader, '_receipt_attempted', True)
                if used or not call._input_export_published:
                    raise store.Refused('one reply after original source publication required')
                cut = call._inputs._deadline

                def check():
                    if reader is not call._reply_reader:
                        raise store.Refused('original borrowed reply reader required')
                    call.check_preparation()
                    guard(cut, call._cancel)

                with selectors.DefaultSelector() as selector:
                    check()
                    selector.register(reader._fd, selectors.EVENT_READ)

                    def read(size):
                        nonlocal cut
                        while True:
                            check()
                            if not selector.select(min(max(0, cut-time.monotonic()), 0.05)):
                                continue
                            check()
                            try:
                                data = os.read(reader._fd, size)
                            except (BlockingIOError, InterruptedError):
                                continue
                            if data and call._response_cut is None:
                                cut = min(cut, time.monotonic()+5)
                                object.__setattr__(call, '_response_cut', cut)
                            check()
                            return data

                    def exact(size):
                        data = bytearray()
                        while len(data) < size:
                            part = read(min(size-len(data), 65536))
                            if not part:
                                raise store.Refused('incomplete original Call reply')
                            data.extend(part)
                        return bytes(data)

                    length = int.from_bytes(exact(4), 'big')
                    if not 0 < length <= MAX_FRAME_BYTES:
                        raise store.Refused('bounded original reply metadata required')
                    size = _body_length(exact(length), call)
                    body = exact(size)
                    if read(1):
                        raise store.Refused('extra bytes after original Call reply')
                check()
                reply = object.__new__(GuestCallReply)
                object.__setattr__(reply, '_call', call)
                object.__setattr__(reply, '_body', body)
                return reply
        except BaseException as error:
            failures = [error]
            try:
                call._cancel.set()
            except BaseException as cleanup:
                failures.append(cleanup)
            # A serial Call borrows its root slot's reader through VM cleanup.
            # Cancellation poisons this once-only receipt without releasing that
            # physical owner; the fixed outer startup later drains every slot.
            if type(reader) is GuestReplyReader and call._source_slot is None:
                try:
                    reader.close()  # One-call input owner; no source/root owner released.
                except BaseException as cleanup:
                    failures.append(cleanup)
            if len(failures) > 1:
                raise BaseExceptionGroup('reply receipt and stop failed', failures) from None
            raise
