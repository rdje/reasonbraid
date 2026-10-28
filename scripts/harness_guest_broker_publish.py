"""One bounded metadata send on original prepared control; no Node permission."""
import os
import selectors
import socket
import time

from harness_guest_broker_call import GuestBrokerCall
import harness_private_store as store
from harness_worker_control import (MAX_WAIT_SECONDS, check_channel, write_channel_fd,
                                    is_control_channel, close_channel)


def _current(call, channel, deadline):
    call.check_preparation()
    check_channel(channel)
    if (channel is not call._inputs._control_channel or channel.fileno() < 0
            or os.get_inheritable(channel.fileno()) or os.get_blocking(channel.fileno())
            or (type(channel) is socket.socket and channel.getblocking())
            or time.monotonic() >= deadline):
        raise store.Refused('current original call publication required')


def publish(call):
    """Claim before checks/I/O; never reset/retry or close call/input scopes.

    The original preparation borrows its channel from the fixed worker flow.
    Socket shape or successful send proves no issuer/Node/source authority.
    The caller owns/join any worker threads and retains input scopes for cleanup.
    """
    if type(call) is not GuestBrokerCall:
        raise store.Refused('original guest broker call required')
    channel = None
    try:
        # Retain call descriptors through every source check and write. Root
        # cancellation remains independently visible while waiting for output.
        with call._lock:
            prior = call._publication_attempted
            object.__setattr__(call, '_publication_attempted', True)
            channel = call._inputs._control_channel
            if prior or call._closed or not is_control_channel(channel):
                raise store.Refused('one original bound publication required')
            deadline = min(call._inputs._deadline, time.monotonic()+MAX_WAIT_SECONDS)
            _current(call, channel, deadline)
            data = call.offer_frame()
            with selectors.DefaultSelector() as selector:
                selector.register(write_channel_fd(channel), selectors.EVENT_WRITE)
                while data:
                    _current(call, channel, deadline)
                    remaining = deadline-time.monotonic()
                    if not selector.select(min(max(remaining, 0), 0.05)):
                        continue
                    _current(call, channel, deadline)
                    try:
                        count = channel.send(data)
                    except BlockingIOError:
                        continue
                    if count <= 0:
                        raise store.Refused('original publication channel closed')
                    data = data[count:]
            _current(call, channel, deadline)
    except BaseException:
        if is_control_channel(channel):
            close_channel(channel)
        raise
