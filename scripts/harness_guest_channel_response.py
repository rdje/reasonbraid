"""Exact original reply delivery through the held guest FIFO, never authority."""

import os
import selectors
import threading
import time

from harness_guest_broker_response import GuestCallReply
from harness_guest_input_capsule import _PrivateOwner
from harness_inference_broker import response_frame
import harness_private_store as store
from harness_provider_credentials import guard
from harness_provider_response import MAX_RESPONSE_BYTES


class GuestResponseDelivery(_PrivateOwner):
    """Immutable original local FIFO write binding, never a cleanup permit."""
    __slots__ = ('_call', '_reply', '_channel')

    def __init__(self):
        raise TypeError('actual original FIFO delivery required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('original delivery cannot be extended')

    def require_original(self, call, reply, channel):
        """Compare actual retained objects, including after expiry/closure.

        This performs no work guard. The later original controller must check
        its live root/Event/cut and actual source completion independently.
        """
        if (call is not self._call or reply is not self._reply or channel is not self._channel
                or call.response_delivery is not self):
            raise store.Refused('delivery belongs to exact original Call/reply/channel')

    def __repr__(self):
        return '<GuestResponseDelivery private original local write>'


def write_response(channel, reply):
    from harness_guest_broker_call import GuestBrokerCall
    from harness_guest_channel import GuestInferenceChannel
    # Reject foreign objects before claiming or cancelling any original Call.
    if type(channel) is not GuestInferenceChannel or type(reply) is not GuestCallReply:
        raise store.Refused('original inference channel and protected reply required')
    call = reply._call
    if (type(call) is not GuestBrokerCall or call._inputs._reader is not channel
            or call._inputs._guest is not channel._session):
        raise store.Refused('reply belongs to its exact original inference channel')
    try:
        with channel._write_lock, call._lock:
            if channel._writer_thread is not None:
                channel._closed.set()
                raise store.Refused('one original guest write scope required')
            channel._writer_thread = threading.get_ident()
            try:
                prior = call._response_delivery_attempted
                object.__setattr__(call, '_response_delivery_attempted', True)
                if prior or call._response_cut is None:
                    raise store.Refused('one delivery from original reply receipt required')
                # Reuse the first-byte cut. Delivery never renews the reply's
                # five-second window or the original parent lifetime.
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
                    raise store.Refused('bounded original response body required')
                data = response_frame(200, body)
                with selectors.DefaultSelector() as selector:
                    selector.register(channel._write_fd, selectors.EVENT_WRITE)
                    offset = 0
                    while offset < len(data):
                        check()
                        if not selector.select(min(max(0, cut-time.monotonic()), 0.05)):
                            continue
                        check()
                        try:
                            size = os.write(channel._write_fd, data[offset:offset+65536])
                        except (BlockingIOError, InterruptedError):
                            continue
                        if not 0 < size <= len(data)-offset:
                            raise store.Refused('original FIFO write made no bounded progress')
                        offset += size
                        check()
                check()
                delivery = object.__new__(GuestResponseDelivery)
                for name, value in (('_call', call), ('_reply', reply), ('_channel', channel)):
                    object.__setattr__(delivery, name, value)
                check()  # New owner construction cannot move the original cut.
                object.__setattr__(call, '_response_delivered', True)
                channel._responses += 1
                object.__setattr__(call, '_response_delivery', delivery)
            except BaseException:
                channel._closed.set()  # poison before another writer gets its lock
                raise
            finally:
                channel._writer_thread = None
    except BaseException as error:
        failures = [error]
        try:
            call._cancel.set()
        except BaseException as cleanup:
            failures.append(cleanup)
        # Both role locks have unwound before stopping the original FIFO pair.
        try:
            channel.close()
        except BaseException as cleanup:
            failures.append(cleanup)
        if len(failures) > 1:
            raise BaseExceptionGroup('guest reply delivery and stop failed', failures) from None
        raise
