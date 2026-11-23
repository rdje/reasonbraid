"""Original system Task FIFO/request/slot custody, without provider permission."""
from contextlib import ExitStack
import json
import threading

from harness_guest_request import GuestRequestInput
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_credentials import ValidatedRequest, guard
from harness_system_broker_inputs import SystemBrokerInputs, _event, _cleanup_error
from harness_system_input_capsule import _SystemOwner


class SystemBrokerCall(_SystemOwner):
    """Own one original staged request; borrow its exact inputs and claimed slot.

    Claims a resource slot before reading the actual FIFO. Original controller
    ordering/Node grants remain mandatory; sequence/offer DATA supplies neither.
    No CA copy, key, query, provider child or VM execution occurs here.
    """
    __slots__ = ('_stack', '_lock', '_closed', '_inputs', '_sequence', '_cancel',
                 '_source_slot', '_reply_reader', '_staged', '_input_export_attempted',
                 '_input_export_published', '_response_attempted', '_response_cut',
                 '_response_delivery_attempted', '_response_delivered', '_response_delivery',
                 '_publication_attempted')

    def __init__(self, inputs, sequence):
        if hasattr(self, '_stack'):
            raise TypeError('system broker call cannot be reinitialized')
        for name, value in (('_stack', ExitStack()), ('_lock', threading.RLock()),
                            ('_closed', False), ('_input_export_attempted', False),
                            ('_input_export_published', False), ('_response_attempted', False),
                            ('_response_cut', None), ('_response_delivery_attempted', False),
                            ('_response_delivered', False), ('_response_delivery', None),
                            ('_publication_attempted', False)):
            object.__setattr__(self, name, value)
        try:
            if (type(inputs) is not SystemBrokerInputs or type(sequence) is not int
                    or not 1 <= sequence <= 2**63-1):
                raise store.Refused('original system inputs and bounded sequence required')
            object.__setattr__(self, '_inputs', inputs)
            object.__setattr__(self, '_sequence', sequence)
            inputs.check_preparation()
            cancel = _event(inputs._cancel)
            object.__setattr__(self, '_cancel', cancel)
            slot = inputs._serial_startup.claim_slot(sequence)
            object.__setattr__(self, '_source_slot', slot)
            object.__setattr__(self, '_reply_reader', slot.reply_reader)
            frame = inputs._reader.read_request()
            inputs.check_preparation()
            # Session checks stay outside the provider lock, as in fixture staging.
            with inputs._lock:
                if inputs._closed:
                    raise store.Refused('closed original system inputs')
                guard(inputs._deadline, cancel)
                inputs._profile.check()
                request = ValidatedRequest(inputs._profile, frame)
                maximum = inputs.offer.provider.maximum
                if strict_json(request.encoded)['max_output_tokens'] > maximum.output_tokens:
                    original = strict_json(frame)
                    if 'max_output_tokens' in original['body']:
                        raise store.Refused('explicit output exceeds system call maximum')
                    # Only actual completed Task input reaches this factory. Lower
                    # the implicit default; explicit values stay exact/refusing.
                    original['body']['max_output_tokens'] = maximum.output_tokens
                    frame = json.dumps(original, allow_nan=False, separators=(',', ':')).encode()
                    request = ValidatedRequest(inputs._profile, frame)
                if (len(request.encoded) > maximum.request_bytes
                        or strict_json(request.encoded)['max_output_tokens'] > maximum.output_tokens):
                    raise store.Refused('canonical request exceeds system call maximum')
                guard(inputs._deadline, cancel)
                staged = self._stack.enter_context(GuestRequestInput(
                    inputs._profile, frame, deadline=inputs._deadline, cancel=cancel))
                object.__setattr__(self, '_staged', staged)
                guard(inputs._deadline, cancel)
            self.check_preparation()
        except BaseException as error:
            object.__setattr__(self, '_closed', True)
            failures = [error]
            operations = [self._stack.close]
            if type(inputs) is SystemBrokerInputs:
                operations.extend((lambda: _event(inputs._cancel).set(), inputs._serial_startup.close))
            for operation in operations:
                try:
                    operation()
                except BaseException as cleanup:
                    failures.append(cleanup)
            if len(failures) > 1:
                raise BaseExceptionGroup('system call construction and cleanup failed', failures) from None
            raise

    def check(self):
        """Inspect original request metadata after expiry, without a new grant."""
        with self._lock:
            if self._closed:
                raise store.Refused('closed system broker call')
            inputs = self._inputs
            inputs.check()
            with inputs._lock:
                if inputs._closed or self._staged.request.profile is not inputs._profile:
                    raise store.Refused('original staged system profile required')
                self._staged.check()

    def check_preparation(self):
        self._inputs.check_preparation()
        self._inputs._serial_startup._require_claimed_slot(self._source_slot, self._sequence)
        if self._reply_reader is not self._source_slot._reply:
            raise store.Refused('original system Call reply binding required')
        self._reply_reader.check()
        self.check()
        guard(self._inputs._deadline, self._cancel)
        self._inputs.check_preparation()

    def offer_frame(self):
        """Encode shared serial call labels only; never send or authorize work."""
        from harness_serial_control import _offer_frame
        self.check_preparation()
        frame = _offer_frame(self._staged.offer_frame(self._inputs.offer.guest.scope_id, self._sequence))
        self.check_preparation()
        return frame

    def receive_response(self):
        """Receive once from this original slot; no caller bytes/FD/cut/result."""
        from harness_system_broker_response import receive_response
        return receive_response(self)

    def parse_notice(self, payload):
        """Compare closed serial labels, also after closure; no lifecycle grant."""
        from harness_serial_control import parse_notice
        notice = parse_notice(payload)
        if (notice.scope_id != self._inputs.offer.guest.scope_id
                or notice.sequence != self._sequence):
            raise store.Refused('original system Call notice labels required')
        return notice

    def publish(self):
        """Publish original call DATA once; never a Node or spending permit."""
        import selectors
        import time
        from harness_worker_control import (check_channel, write_channel_fd,
                                            MAX_WAIT_SECONDS)
        channel = self._inputs._control_channel
        try:
            with self._lock:
                prior = self._publication_attempted
                object.__setattr__(self, '_publication_attempted', True)
                if prior:
                    raise store.Refused('one original system Call publication required')
                cut = min(self._inputs._deadline, time.monotonic()+MAX_WAIT_SECONDS)

                def check():
                    self.check_preparation()
                    check_channel(channel)
                    guard(cut, self._cancel)

                check()
                data = self.offer_frame()
                with selectors.DefaultSelector() as selector:
                    selector.register(write_channel_fd(channel), selectors.EVENT_WRITE)
                    while data:
                        check()
                        if not selector.select(min(max(0, cut-time.monotonic()), .05)):
                            continue
                        check()
                        try:
                            count = channel.send(data)
                        except (BlockingIOError, InterruptedError):
                            continue
                        if not 0 < count <= len(data):
                            raise store.Refused('original system publication made no bounded progress')
                        data = data[count:]
                check()
        except BaseException as error:
            # The actual parent may still be reading this typed control owner.
            # Its flow joins that reader before finishing physical channel
            # custody. Cancel work here; never stop the live read owner.
            _cleanup_error(error, self._cancel.set,
                           'system Call publication and cancellation failed')
            raise

    @property
    def response_delivery(self):
        """Original local FIFO write DATA, including after closure; no authority."""
        with self._lock:
            return self._response_delivery

    @property
    def staged(self):
        self.check()
        return self._staged

    def _claim_close(self):
        with self._lock:
            if self._closed:
                return False
            object.__setattr__(self, '_closed', True)
            return True

    def close(self):
        if self._claim_close():
            self._stack.close()

    def __enter__(self):
        try:
            self.check_preparation()
            return self
        except BaseException as error:
            _cleanup_error(error, self.close, 'system Call check and cleanup failed')
            raise

    def __exit__(self, kind, error, traceback):
        if error is None:
            self.close()
        else:
            _cleanup_error(error, self.close, 'system Call use and cleanup failed')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system broker call cannot be extended')

    def __repr__(self):
        return '<SystemBrokerCall private original staged input>'
