"""Original mailbox private reply receipt and exact guest FIFO write; no accounting."""
from contextlib import contextmanager
import hashlib
import os
import selectors
import time

from harness_guest_input_capsule import _PrivateOwner
from harness_guest_reply_pipe import GuestReplyReader
from harness_inference_broker import response_frame
from harness_mailbox_input_export import MailboxInputExport, _sources, _pins
from harness_mailbox_producer_call import MailboxProducerCall
from harness_mailbox_producer_inputs import _position
from harness_mailbox_work import _check_work
import harness_mailbox_source_messages as wire
import harness_private_store as store
from harness_runtime_profile import _preparation_guard


class MailboxProducerReply(_PrivateOwner):
    """Complete immutable original bytes after full metadata/body/digest/EOF checks."""
    __slots__ = ('_call', '_body', '_metadata')

    def __init__(self):
        raise TypeError('actual original mailbox private response required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox response cannot be extended')

    def body_for(self, call):
        """Identity-bound DATA access after close/cut too, never new-use authority."""
        if call is not self._call:
            raise store.Refused('response belongs to exact original mailbox Call')
        return self._body

    @property
    def metadata_data(self):
        return self._metadata

    def __repr__(self):
        return '<MailboxProducerReply private original transport DATA>'


class MailboxProducerDelivery(_PrivateOwner):
    """Actual local full FIFO write binding, not consumption or completion proof."""
    __slots__ = ('_call', '_reply', '_vm', '_fifo')

    def __init__(self):
        raise TypeError('actual original mailbox guest delivery required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox delivery cannot be extended')

    def require_original(self, call, reply):
        """Actual object comparison only, including after original cleanup."""
        if (call is not self._call or reply is not self._reply
                or call.response_delivery is not self):
            raise store.Refused('delivery belongs to exact original mailbox Call/response')

    def __repr__(self):
        return '<MailboxProducerDelivery private original local write DATA>'


@contextmanager
def _operation(call, attempted, active):
    if type(call) is not MailboxProducerCall:
        raise store.Refused('actual original mailbox Call required')
    state = call._state()
    startup = state.startup()  # Strong actual root throughout native I/O/cleanup.
    claimed, initial = False, None
    try:
        with state.lock, call._lock:
            if getattr(call, attempted):
                raise store.Refused('original mailbox response operation already claimed')
            claimed = True
            object.__setattr__(call, attempted, True)
            object.__setattr__(call, active, True)  # Before checks, waits or bytes.
        yield state
        if state.startup() is not startup:
            raise store.Refused('same original mailbox startup required')
    except BaseException as error:
        if not claimed:
            raise
        initial = error
        call._remember_failure(state, error)
        raise
    finally:
        if claimed:
            with call._lock:
                object.__setattr__(call, active, False)
            if initial is not None:
                call._failed_cleanup(state, initial)


def _live(call, state, cut):
    state.guard()
    if (call._state() is not state or call._closed or not call._complete
            or call._staged._producer._closed or call._staged._closed):
        raise store.Refused('current original mailbox response owners required')
    _preparation_guard(cut, state.signal.is_set)


def _check(call, state, cut, *, full=True):
    # Semantic validation of immutable request DATA belongs at the boundaries.
    # Before each native read/write still check original files/bytes/names and
    # actual root/slot/export pins without recursively re-decoding the request.
    _live(call, state, cut)
    exported = call._input_export
    if (not call.published or type(exported) is not MailboxInputExport
            or exported._call is not call or not exported.published):
        raise store.Refused('actual original published Call/source export required')
    if full:
        call.check_preparation()
        exported._current(state)
    else:
        state.check_profiles()
        _check_work(state)
        call._staged._body.check()
        if not state.system:
            call._staged._certificate.check()
        startup = state.startup()
        startup._root._require_claimed_slot(call._source_slot, call.data.sequence)
        call._reply_reader.check()
        channel = exported._channel
        if (call._source_slot is not startup._root._slots[_position(state, call._staged._producer)]
                or call._reply_reader is not call._source_slot._reply
                or call._request._call is not call.data
                or call._request.profile is not state.provider
                or call._request.encoded != call._staged._canonical
                or exported._closed or channel is not call._source_slot._bridge
                or _sources(call, state) != exported._descriptors
                or _pins(call, state, exported._descriptors) != exported._pins):
            raise store.Refused('same current original mailbox source binding required')
        held = os.fstat(channel.fileno())
        # Terminal source reception ends the bridge directions. Darwin can
        # change its socket mode bits then; require the retained object/identity
        # and flags, never the unused slot's original writable-mode predicate.
        if (exported._identity != (held.st_dev, held.st_ino)
                or os.get_inheritable(channel.fileno()) or os.get_blocking(channel.fileno())
                or channel.getblocking()):
            raise store.Refused('same held original mailbox source bridge required')
    _preparation_guard(cut, state.signal.is_set)


def _receive(call):
    with _operation(call, '_response_attempted', '_response_active') as state:
        _check(call, state, call._deadline)
        reader = call._reply_reader
        if type(reader) is not GuestReplyReader:
            raise store.Refused('actual frozen original mailbox reply reader required')
        with reader._lock:
            if reader._receipt_attempted:
                raise store.Refused('original mailbox reply reader already claimed')
            object.__setattr__(reader, '_receipt_attempted', True)
        cut = call._deadline

        def check(*, full=False):
            _check(call, state, cut, full=full)
            if reader is not call._reply_reader:
                raise store.Refused('same frozen original mailbox reply reader required')
            reader.check()

        with selectors.DefaultSelector() as selector:
            check()
            selector.register(reader._fd, selectors.EVENT_READ)

            def read(size):
                nonlocal cut
                while True:
                    _live(call, state, cut)
                    if not selector.select(min(.05, max(0, cut-time.monotonic()))):
                        continue
                    check()
                    try:
                        part = os.read(reader._fd, size)
                    except (BlockingIOError, InterruptedError):
                        continue
                    if part and call._response_cut is None:
                        cut = min(cut, time.monotonic()+5)
                        object.__setattr__(call, '_response_cut', cut)
                    _live(call, state, cut)
                    return part

            def exact(size):
                data = bytearray()
                while len(data) < size:
                    part = read(min(65536, size-len(data)))
                    if not part:
                        raise store.Refused('incomplete original mailbox private response')
                    data.extend(part)
                return bytes(data)

            size = int.from_bytes(exact(4), 'big')
            if not 1 <= size <= wire.MAX_FRAME_BYTES:
                raise store.Refused('bounded original mailbox response metadata required')
            metadata = wire.parse_response(exact(size))
            if metadata.call != call.data:
                raise store.Refused('full original mailbox response Call match required')
            body = exact(metadata.response_bytes)
            if hashlib.sha256(body).hexdigest() != metadata.response_sha256:
                raise store.Refused('complete original mailbox response digest required')
            if read(1):
                raise store.Refused('extra bytes after original mailbox private response')
        reply = object.__new__(MailboxProducerReply)
        for name, value in (('_call', call), ('_body', body), ('_metadata', metadata)):
            object.__setattr__(reply, name, value)
        with state.lock, call._lock:
            check(full=True)
            object.__setattr__(call, '_response', reply)
        return reply


def _deliver(call):
    with _operation(call, '_delivery_attempted', '_delivery_active') as state:
        cut, reply = call._response_cut, call._response
        if cut is None or type(reply) is not MailboxProducerReply or reply._call is not call:
            raise store.Refused('actual complete original mailbox response required')
        _check(call, state, cut)
        actual = state.vm
        fifo = actual._fifos[0]  # Borrow only the original held inference.in.

        def check(*, full=False):
            _check(call, state, cut, full=full)
            if (state.vm is not actual or actual._fifos[0] is not fifo
                    or fifo[0] != 'inference.in' or os.get_blocking(fifo[1])
                    or call._response is not reply):
                raise store.Refused('same original nonblocking mailbox guest response FIFO required')

        check()
        body = reply.body_for(call)
        if type(body) is not bytes or not 1 <= len(body) <= wire.MAX_RESPONSE_BYTES:
            raise store.Refused('bounded actual original mailbox response body required')
        data = response_frame(200, body)
        with selectors.DefaultSelector() as selector:
            selector.register(fifo[1], selectors.EVENT_WRITE)
            offset = 0
            while offset < len(data):
                _live(call, state, cut)
                if not selector.select(min(.05, max(0, cut-time.monotonic()))):
                    continue
                check()
                try:
                    count = os.write(fifo[1], data[offset:offset+65536])
                except (BlockingIOError, InterruptedError):
                    continue
                if not 0 < count <= min(65536, len(data)-offset):
                    raise store.Refused('original mailbox guest write made no bounded progress')
                offset += count
                _live(call, state, cut)
        delivery = object.__new__(MailboxProducerDelivery)
        for name, value in (('_call', call), ('_reply', reply), ('_vm', actual), ('_fifo', fifo)):
            object.__setattr__(delivery, name, value)
        with state.lock, call._lock:
            check(full=True)
            object.__setattr__(call, '_response_delivery', delivery)
        return delivery
