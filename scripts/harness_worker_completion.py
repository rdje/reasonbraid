"""Bounded private completion data from the original protected producer only."""
import json
import math
import os
import selectors
import socket
import threading
import time

import harness_private_store as store
from harness_provider_credentials import ValidatedRequest
from harness_provider_receipt import CompletedResponse, MAX_COUNT
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES


class WorkerCompletion:
    """Immutable sanitized frame with one consuming send, not Node authority.

    The fixed bootstrap constructs this from its own producer result while the
    original session is valid, then sends only after protected session cleanup.
    No file/child/key/response text is retained by this transport owner.
    """
    __slots__ = ('_encoded', '_lifetime', '_cancel', '_used', '_lock')

    def __init__(self, result, request, scope_id, call_id, *, lifetime, cancel):
        if hasattr(self, '_encoded'):
            raise TypeError('worker completion cannot be reinitialized')
        try:
            if (type(result) is not tuple or len(result) != 2
                    or type(result[0]) is not CompletedResponse
                    or type(request) is not ValidatedRequest
                    or not result[0].belongs_to(request)
                    or any(type(value) is not str or not IDENTIFIER.fullmatch(value)
                           for value in (scope_id, call_id))
                    or type(cancel) is not threading.Event
                    or type(lifetime) not in (int, float) or not math.isfinite(lifetime)
                    or not 0 < lifetime-time.monotonic() <= 30 or cancel.is_set()):
                raise store.Refused('original current worker completion required')
            usage = result[0].usage
            if any(value is not None and (type(value) is not int or not 0 <= value <= MAX_COUNT)
                   for value in usage.values()):
                raise store.Refused('independent representable completion usage required')
            value = {'protocol': 1, 'kind': 'completed', 'scope_id': scope_id, 'call_id': call_id,
                     'calls': 1, 'input_tokens': usage['input_tokens'],
                     'output_tokens': usage['output_tokens']}
            encoded = json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')
            if not 0 < len(encoded) <= MAX_FRAME_BYTES:
                raise store.Refused('bounded completion frame required')
            object.__setattr__(self, '_encoded', encoded)
            object.__setattr__(self, '_lifetime', lifetime)
            object.__setattr__(self, '_cancel', cancel)
            object.__setattr__(self, '_used', [False])
            object.__setattr__(self, '_lock', threading.Lock())
        except (store.Refused, OSError, TypeError, ValueError, KeyError, AttributeError):
            raise store.Refused('private worker completion refused') from None

    def __setattr__(self, name, value):
        raise AttributeError('worker completion is read-only')

    def __delattr__(self, name):
        raise AttributeError('worker completion is read-only')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('worker completion cannot be extended')

    def __copy__(self):
        raise TypeError('worker completion cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('worker completion cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('worker completion cannot be serialized')

    def __repr__(self):
        return '<WorkerCompletion private single-use frame>'

    def _check(self, channel, deadline):
        if (type(channel) is not socket.socket or channel.family != socket.AF_UNIX
                or channel.type != socket.SOCK_STREAM or channel.getsockname() not in ('', b'')
                or channel.getpeername() not in ('', b'')
                or os.get_inheritable(channel.fileno()) or os.get_blocking(channel.fileno())
                or type(deadline) not in (int, float) or not math.isfinite(deadline)
                or not 0 < deadline-time.monotonic() <= 5 or deadline > self._lifetime
                or self._cancel.is_set()):
            raise store.Refused('current original completion channel/deadline required')

    def send(self, channel, *, deadline):
        """Consume before checks/I/O; partial/error/cancel never permits retry."""
        with self._lock:
            prior = self._used[0]
            self._used[0] = True
        try:
            if prior:
                raise store.Refused('worker completion already consumed')
            self._check(channel, deadline)
            data = len(self._encoded).to_bytes(4, 'big')+self._encoded
            with selectors.DefaultSelector() as selector:
                selector.register(channel, selectors.EVENT_WRITE)
                while data:
                    self._check(channel, deadline)
                    if not selector.select(min(0.05, max(0, deadline-time.monotonic()))):
                        continue
                    self._check(channel, deadline)
                    try:
                        count = channel.send(data)
                    except BlockingIOError:
                        continue
                    if count <= 0:
                        raise store.Refused('worker completion channel closed')
                    data = data[count:]
            self._check(channel, deadline)
        except BaseException as error:
            if type(channel) is socket.socket:
                channel.close()
            if isinstance(error, (store.Refused, OSError, TypeError, ValueError)):
                raise store.Refused('private worker completion refused') from None
            raise
