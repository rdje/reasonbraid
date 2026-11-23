"""Original system reply pipe and guest FIFO delivery; no Node/outcome proof."""
import os
import selectors
import threading
import time

from harness_guest_channel import GuestInferenceChannel
from harness_guest_reply_pipe import GuestReplyReader
from harness_inference_broker import response_frame
import harness_private_store as store
from harness_provider_credentials import guard
from harness_system_input_capsule import _SystemOwner
from harness_system_response_wire import MAX_RESPONSE_BYTES, parse_metadata
from harness_worker_control import MAX_FRAME_BYTES


class SystemCallReply(_SystemOwner):
    """Immutable pipe bytes for one exact original Call, even after its closure."""
    __slots__ = ('_call', '_body')

    def __init__(self):
        raise TypeError('original system reply receipt required')

    def body_for(self, call):
        if call is not self._call:
            raise store.Refused('reply belongs to exact original system Call')
        return self._body

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system reply cannot be extended')

    def __repr__(self):
        return '<SystemCallReply private original transport DATA>'


class SystemResponseDelivery(_SystemOwner):
    """Original completed local FIFO write; no guest-consumption/cleanup proof."""
    __slots__ = ('_call', '_reply', '_channel')

    def __init__(self):
        raise TypeError('actual original system FIFO delivery required')

    def require_original(self, call, reply, channel):
        if (call is not self._call or reply is not self._reply or channel is not self._channel
                or call.response_delivery is not self):
            raise store.Refused('exact original system delivery owners required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system delivery cannot be extended')

    def __repr__(self):
        return '<SystemResponseDelivery private original local write DATA>'


def _stop(error, operations, message):
    failures = [error]
    for operation in operations:
        try:
            operation()
        except BaseException as cleanup:
            if cleanup is not error:
                failures.append(cleanup)
    if len(failures) > 1:
        raise BaseExceptionGroup(message, failures) from None


def receive_response(call):
    from harness_system_broker_call import SystemBrokerCall
    if type(call) is not SystemBrokerCall:
        raise store.Refused('actual original system Call required')
    reader = call._reply_reader
    try:
        with call._lock:
            prior = call._response_attempted
            object.__setattr__(call, '_response_attempted', True)
            if prior or type(reader) is not GuestReplyReader:
                raise store.Refused('one actual system typed reply receipt required')
            with reader._lock:
                used = reader._receipt_attempted
                object.__setattr__(reader, '_receipt_attempted', True)
                if used or not call._input_export_published:
                    raise store.Refused('one reply after original system export required')
                cut = call._inputs._deadline

                def check():
                    if reader is not call._reply_reader:
                        raise store.Refused('original borrowed system reply reader required')
                    call.check_preparation()
                    guard(cut, call._cancel)

                with selectors.DefaultSelector() as selector:
                    check()
                    selector.register(reader._fd, selectors.EVENT_READ)

                    def read(size):
                        nonlocal cut
                        while True:
                            check()
                            if not selector.select(min(max(0, cut-time.monotonic()), .05)):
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
                                raise store.Refused('incomplete original system reply')
                            data.extend(part)
                        return bytes(data)

                    length = int.from_bytes(exact(4), 'big')
                    if not 0 < length <= MAX_FRAME_BYTES:
                        raise store.Refused('bounded system reply metadata required')
                    metadata = parse_metadata(exact(length), scope_id=call._inputs.offer.guest.scope_id,
                                              sequence=call._sequence)
                    if metadata.response_bytes > call._inputs.offer.provider.maximum.response_bytes:
                        raise store.Refused('system reply exceeds original host maximum')
                    body = exact(metadata.response_bytes)
                    if read(1):
                        raise store.Refused('extra bytes after original system reply')
                check()
                reply = object.__new__(SystemCallReply)
                object.__setattr__(reply, '_call', call)
                object.__setattr__(reply, '_body', body)
                return reply
    except BaseException as error:
        # This Call always borrows a claimed original serial slot. Poison its
        # once-only receipt, retaining physical reader/source/root until cleanup.
        _stop(error, (call._cancel.set,), 'system reply receipt and stop failed')
        raise


def write_response(channel, reply):
    from harness_system_broker_call import SystemBrokerCall
    if type(channel) is not GuestInferenceChannel or type(reply) is not SystemCallReply:
        raise store.Refused('actual guest FIFO and original system reply required')
    call = reply._call
    if (type(call) is not SystemBrokerCall or call._inputs._reader is not channel
            or call._inputs._guest is not channel._session):
        raise store.Refused('system reply belongs to exact original guest channel')
    try:
        with channel._write_lock, call._lock:
            if channel._writer_thread is not None:
                channel._closed.set()
                raise store.Refused('one original system FIFO write scope required')
            channel._writer_thread = threading.get_ident()
            try:
                prior = call._response_delivery_attempted
                object.__setattr__(call, '_response_delivery_attempted', True)
                if prior or call._response_cut is None:
                    raise store.Refused('one delivery from original system reply required')
                cut = min(channel._deadline, call._response_cut)

                def check():
                    channel._guard()
                    call.check_preparation()
                    channel._check_source(writing=True)
                    guard(cut, call._cancel)

                check()
                body = reply.body_for(call)
                if (type(body) is not bytes or not 0 < len(body) <= min(
                        MAX_RESPONSE_BYTES, call._inputs.offer.provider.maximum.response_bytes)):
                    raise store.Refused('bounded original system response body required')
                data = response_frame(200, body)
                with selectors.DefaultSelector() as selector:
                    selector.register(channel._write_fd, selectors.EVENT_WRITE)
                    offset = 0
                    while offset < len(data):
                        check()
                        if not selector.select(min(max(0, cut-time.monotonic()), .05)):
                            continue
                        check()
                        try:
                            size = os.write(channel._write_fd, data[offset:offset+65536])
                        except (BlockingIOError, InterruptedError):
                            continue
                        if not 0 < size <= len(data)-offset:
                            raise store.Refused('original system FIFO made no bounded progress')
                        offset += size
                        check()
                check()
                delivery = object.__new__(SystemResponseDelivery)
                for name, value in (('_call', call), ('_reply', reply), ('_channel', channel)):
                    object.__setattr__(delivery, name, value)
                check()
                object.__setattr__(call, '_response_delivered', True)
                channel._responses += 1
                object.__setattr__(call, '_response_delivery', delivery)
                return delivery
            except BaseException:
                channel._closed.set()
                raise
            finally:
                channel._writer_thread = None
    except BaseException as error:
        # Leave both role locks before waiting for FIFO cleanup. No original
        # Call/Inputs/startup/source owner is released by this local stop.
        _stop(error, (call._cancel.set, channel.close), 'system FIFO delivery and stop failed')
        raise
