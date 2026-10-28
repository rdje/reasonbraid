"""Bounded fixture readiness sender; no worker authentication or dispatch grant.

The trusted caller transfers one anonymous socket and retains the prepared
invocation and protected resources. This module never starts a child or model.
"""

import json
import math
import os
import re
import selectors
import socket
import threading
import time

from harness_inference_broker import strict_json
from harness_prepared_provider import PreparedFixtureCall
import harness_private_store as store

MAX_FRAME_BYTES = 4096
MAX_WAIT_SECONDS = 5
IDENTIFIER = re.compile(r'[A-Za-z0-9_-]{1,256}')


def _pipe_control(channel):
    # Lazy import: the pipe factory itself prepares its borrowed socket0.
    from harness_data_control import FixedDataControl
    return type(channel) is FixedDataControl


def is_control_channel(channel):
    """Exact local type only; this authenticates no creator or Node."""
    return type(channel) is socket.socket or _pipe_control(channel)


def _anonymous_socket(channel):
    if (type(channel) is not socket.socket or channel.family != socket.AF_UNIX
            or channel.type != socket.SOCK_STREAM or channel.getsockname() not in ('', b'')
            or channel.getpeername() not in ('', b'')):
        raise store.Refused('bound anonymous worker control required')


def prepare_channel(channel):
    """Prepare an exact anonymous socket or check held typed control pipes."""
    if type(channel) is not socket.socket:
        if not _pipe_control(channel):
            raise store.Refused('original typed worker control required')
        channel.check()
        return
    _anonymous_socket(channel)
    os.set_inheritable(channel.fileno(), False)
    channel.setblocking(False)


def check_channel(channel):
    """Read-only local flags/roles, safe after watcher startup; no FD census."""
    if type(channel) is not socket.socket:
        if not _pipe_control(channel):
            raise store.Refused('original typed worker control required')
        channel.check()
        return
    _anonymous_socket(channel)
    if os.get_inheritable(channel.fileno()) or os.get_blocking(channel.fileno()):
        raise store.Refused('private nonblocking worker control required')


def write_channel_fd(channel):
    """Original sole publisher borrows write readiness, never the read FD."""
    check_channel(channel)
    return channel.fileno() if type(channel) is socket.socket else channel.write_fileno()


def channel_started(channel):
    """Keep typed startup waiting inside its original local lifetime."""
    if type(channel) is socket.socket:
        return time.monotonic()  # Existing legacy entry origin is unchanged.
    if not _pipe_control(channel):
        raise store.Refused('original control clock owner required')
    return channel.startup_started


def close_channel(channel):
    """Stop a known control; typed pipes retain their read end until join."""
    if not is_control_channel(channel):
        raise store.Refused('known original control owner required')
    channel.close()


def finish_channel(channel):
    """Only after the original reader joins; no unknown descriptor is closed."""
    if type(channel) is socket.socket:
        channel.close()
    elif _pipe_control(channel):
        channel.finish()
    else:
        raise store.Refused('known original control owner required')


def validate_dispatch(data, prepared, scope_id, call_id):
    """Match data to the original preparation; no standalone Node authority.

    The fixed launch/channel and fresh Node marker are separate prerequisites.
    The caller retains its sole parent reader and invokes this same protected
    preparation once, without interpreting a dictionary as consumption proof.
    """
    try:
        if (type(data) is not bytes or not 0 < len(data) <= MAX_FRAME_BYTES
                or type(prepared) is not PreparedFixtureCall or prepared.used):
            raise store.Refused('original unused bounded preparation required')
        value = strict_json(data)
        fields = {'protocol', 'kind', 'scope_id', 'call_id', 'request_bytes',
                  'output_tokens', 'response_bytes'}
        if (type(value) is not dict or set(value) != fields
                or type(value['protocol']) is not int or value['protocol'] != 1
                or type(value['kind']) is not str or value['kind'] != 'dispatch'
                or type(value['scope_id']) is not str or value['scope_id'] != scope_id
                or type(value['call_id']) is not str or value['call_id'] != call_id
                or any(type(value[name]) is not int or value[name] <= 0
                       for name in ('request_bytes', 'output_tokens', 'response_bytes'))
                or value['request_bytes'] != prepared.request_bytes
                or value['output_tokens'] != prepared.output_limit
                or value['response_bytes'] != prepared.response_limit):
            raise store.Refused('exact original dispatch data required')
        prepared.check()
    except (store.Refused, OSError, TypeError, ValueError):
        raise store.Refused('private fixture dispatch refused') from None


class FixtureWorkerControl:
    """Own one channel and exact preparation, assuming trusted host Python code.

    The supplied scope/call are data labels; socket shape/possession alone does
    not authenticate their Node or launcher. There is deliberately no dispatch.
    """

    __slots__ = ('_socket', '_prepared', '_scope', '_call', '_deadline', '_used', '_lock')

    def __init__(self, channel, prepared, scope_id, call_id, *, deadline):
        if hasattr(self, '_socket'):
            raise TypeError('worker control cannot be reinitialized')
        if not is_control_channel(channel):
            raise store.Refused('exact worker control owner required')
        self._socket = channel
        try:
            if (type(prepared) is not PreparedFixtureCall
                    or any(type(value) is not str or not IDENTIFIER.fullmatch(value)
                           for value in (scope_id, call_id))):
                raise store.Refused('bound anonymous worker control required')
            prepare_channel(channel)
            self._prepared = prepared
            self._scope = scope_id
            self._call = call_id
            self._deadline = deadline
            self._used = False
            self._lock = threading.Lock()
            self._check()
        except (store.Refused, OSError, TypeError, ValueError):
            self.close()
            raise store.Refused('protected worker readiness refused') from None
        except BaseException:
            self.close()
            raise

    def _check(self):
        check_channel(self._socket)
        if (type(self._deadline) not in (int, float) or not math.isfinite(self._deadline)
                or not 0 < self._deadline - time.monotonic() <= MAX_WAIT_SECONDS
                or self._prepared.used):
            raise store.Refused('current unused fixture preparation required')
        self._prepared.check()

    def announce(self):
        """Claim one send before checks/I/O; failure closes without dispatch/retry.

        Backpressure cannot renew the absolute deadline. Protected input/lease
        cancellation is checked at most every50ms while waiting for writability.
        Closing this control never closes the caller's preparation/resources.
        """
        with self._lock:
            if self._used:
                self.close()
                raise store.Refused('worker readiness already consumed')
            self._used = True
        try:
            self._check()
            value = {'protocol': 1, 'kind': 'ready', 'scope_id': self._scope, 'call_id': self._call,
                     'request_bytes': self._prepared.request_bytes,
                     'output_tokens': self._prepared.output_limit,
                     'response_bytes': self._prepared.response_limit}
            encoded = json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')
            if not 0 < len(encoded) <= MAX_FRAME_BYTES:
                raise store.Refused('bounded worker readiness required')
            data = len(encoded).to_bytes(4, 'big') + encoded
            with selectors.DefaultSelector() as selector:
                selector.register(write_channel_fd(self._socket), selectors.EVENT_WRITE)
                while data:
                    self._check()
                    remaining = self._deadline - time.monotonic()
                    if remaining <= 0:
                        raise store.Refused('worker readiness deadline')
                    if not selector.select(min(remaining, 0.05)):
                        continue
                    self._check()
                    try:
                        count = self._socket.send(data)
                    except BlockingIOError:
                        continue
                    if count <= 0:
                        raise store.Refused('worker readiness closed')
                    data = data[count:]
            self._check()
        except (store.Refused, OSError, TypeError, ValueError):
            self.close()
            raise store.Refused('protected worker readiness refused') from None
        except BaseException:
            self.close()
            raise

    def close(self):
        close_channel(self._socket)

    def __repr__(self):
        return '<FixtureWorkerControl private readiness channel>'

    def __copy__(self):
        raise TypeError('worker control cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('worker control cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('worker control cannot be serialized')

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()
