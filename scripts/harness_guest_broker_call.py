"""Original FIFO request and copied fixture CA custody; no Node/producer grant."""
from contextlib import ExitStack
import json
import threading
from types import MethodType

from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_request import GuestRequestInput
from harness_guest_task_input import TaskInput
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_credentials import ValidatedRequest, guard
from harness_provider_fixture import HeldBytes


class GuestBrokerCall:
    """Own staged input/CA; borrow exact parent through local consuming I/O.

    Construction consumes one original raw FIFO frame, not a Node call allowance.
    The sequence is a data label; serial/once consumption belongs to its controller.
    Construction produces no key, provider child, outcome or usage; publication
    sends metadata only, without Node acceptance or spending authority.
    Actual serial inputs claim their original slot before the FIFO read and
    freeze that slot's reply reader on this Call; shared root fields never change.
    After local I/O/VM cleanup these copies may close without deleting files.
    Actual transferred source leases and Node/process loans stay separately owned.
    """
    __slots__ = ('_stack', '_lock', '_closed', '_inputs', '_cancel', '_sequence',
                 '_staged', '_certificate', '_publication_attempted', '_input_export_attempted',
                 '_input_export_published', '_response_attempted', '_response_cut',
                 '_response_delivery_attempted', '_response_delivered', '_response_delivery',
                 '_source_slot', '_reply_reader')

    def __init__(self, inputs, sequence):
        if hasattr(self, '_stack'):
            raise TypeError('guest broker call cannot be reinitialized')
        object.__setattr__(self, '_stack', ExitStack())
        object.__setattr__(self, '_lock', threading.RLock())
        object.__setattr__(self, '_closed', False)
        object.__setattr__(self, '_publication_attempted', False)
        object.__setattr__(self, '_input_export_attempted', False)
        object.__setattr__(self, '_input_export_published', False)
        object.__setattr__(self, '_response_attempted', False)
        object.__setattr__(self, '_response_cut', None)
        object.__setattr__(self, '_response_delivery_attempted', False)
        object.__setattr__(self, '_response_delivered', False)
        object.__setattr__(self, '_response_delivery', None)
        object.__setattr__(self, '_source_slot', None)
        object.__setattr__(self, '_reply_reader', None)
        try:
            if (type(inputs) is not GuestBrokerInputs or type(sequence) is not int
                    or not 1 <= sequence <= 2**63-1):
                raise store.Refused('original inputs and bounded sequence required')
            object.__setattr__(self, '_inputs', inputs)
            object.__setattr__(self, '_sequence', sequence)
            inputs.check_preparation()
            callback = inputs._cancel
            if (type(callback) is not MethodType or callback.__func__ is not threading.Event.is_set
                    or type(callback.__self__) is not threading.Event):
                raise store.Refused('original parent cancellation Event required')
            # Retain the exact original Event, not a new copy of its flag.
            cancel = callback.__self__
            object.__setattr__(self, '_cancel', cancel)
            if inputs._serial_startup is not None:
                slot = inputs._serial_startup.claim_slot(sequence)
                object.__setattr__(self, '_source_slot', slot)
                object.__setattr__(self, '_reply_reader', slot.reply_reader)
            else:
                object.__setattr__(self, '_reply_reader', inputs._reply_reader)
            frame = inputs._reader.read_request()
            inputs.check_preparation()
            # No Session check while holding this lock: independent guest close
            # uses its own state guard. Hold only provider/CA/local staging here.
            with inputs._lock:
                if inputs._closed:
                    raise store.Refused('closed original broker inputs')
                guard(inputs._deadline, cancel)
                inputs._profile.check()
                inputs._certificate.check()
                request = ValidatedRequest(inputs._profile, frame)
                maximum = inputs.offer.provider.maximum
                if strict_json(request.encoded)['max_output_tokens'] > maximum.output_tokens:
                    task_input = inputs.guest._task_input
                    if (type(task_input) is not TaskInput
                            or strict_json(task_input.data)['version'] not in (1,2)):
                        raise store.Refused('canonical request exceeds host call maximum')
                    original = strict_json(frame)  # Already strictly validated above.
                    if 'max_output_tokens' in original['body']:
                        raise store.Refused('explicit output exceeds host call maximum')
                    # Validated Task DATA normalization only, never Node origin
                    # or call permission. Generic defaults and explicit limits stay.
                    original['body']['max_output_tokens'] = maximum.output_tokens
                    frame = json.dumps(original,allow_nan=False,separators=(',',':')).encode()
                    request = ValidatedRequest(inputs._profile, frame)
                if (len(request.encoded) > maximum.request_bytes
                        or strict_json(request.encoded)['max_output_tokens'] > maximum.output_tokens):
                    raise store.Refused('canonical request exceeds host call maximum')
                guard(inputs._deadline, cancel)
                staged = self._stack.enter_context(GuestRequestInput(
                    inputs._profile, frame, deadline=inputs._deadline, cancel=cancel))
                object.__setattr__(self, '_staged', staged)
                certificate = inputs._certificate.expected
                work = staged.work
                work.create_file('certificate.pem', certificate, maximum=4096)
                held = self._stack.enter_context(HeldBytes(
                    work, 'certificate.pem', certificate, maximum=4096))
                object.__setattr__(self, '_certificate', held)
                inputs._certificate.check()
                guard(inputs._deadline, cancel)
            self.check_preparation()
        except BaseException as error:
            object.__setattr__(self, '_closed', True)
            failures = [error]
            if type(inputs) is GuestBrokerInputs and inputs._serial_startup is not None:
                callback = inputs._cancel
                if (type(callback) is MethodType and callback.__func__ is threading.Event.is_set
                        and type(callback.__self__) is threading.Event):
                    try:
                        callback.__self__.set()
                    except BaseException as cleanup:
                        failures.append(cleanup)
                try:
                    inputs._serial_startup.close()  # No root read/slot close under borrowers.
                except BaseException as cleanup:
                    failures.append(cleanup)
            try:
                self._stack.close()
            except BaseException as cleanup:
                failures.append(cleanup)
            if len(failures) > 1:
                raise BaseExceptionGroup('guest call construction and cleanup failed', failures) from None
            raise

    def check(self):
        """Original source/body metadata, usable after expiry for cleanup."""
        with self._lock:
            if self._closed:
                raise store.Refused('closed guest broker call')
            inputs = self._inputs
            inputs.check()
            with inputs._lock:
                if inputs._closed:
                    raise store.Refused('closed original broker inputs')
                self._staged.check()
                if (self._staged.request.profile is not inputs._profile
                        or self._certificate.work is not self._staged.work
                        or self._certificate.expected != inputs._certificate.expected):
                    raise store.Refused('original staged call association changed')
                self._certificate.check()

    def check_preparation(self):
        self._inputs.check_preparation()
        if self._source_slot is not None:
            self._inputs._serial_startup._require_claimed_slot(self._source_slot, self._sequence)
            if self._reply_reader is not self._source_slot._reply:
                raise store.Refused('original serial Call reply binding required')
            self._reply_reader.check()
        elif self._reply_reader is not self._inputs._reply_reader:
            raise store.Refused('original legacy Call reply binding required')
        self.check()
        guard(self._inputs._deadline, self._cancel)
        self._inputs.check_preparation()

    def offer_frame(self):
        """Encode original staged labels only; no send/once/hold/grant proof."""
        self.check_preparation()
        frame = self._staged.offer_frame(self._inputs.offer.guest.scope_id, self._sequence)
        if self._source_slot is not None:
            from harness_serial_control import _offer_frame
            frame = _offer_frame(frame)
        self.check_preparation()
        return frame

    def publish(self):
        """Attempt one bounded send on this parent's original bound channel.

        Success means metadata bytes sent, never Node acceptance or dispatch.
        Failure poisons that channel and leaves input cleanup with the caller.
        """
        from harness_guest_broker_publish import publish
        return publish(self)

    def parse_notice(self, payload):
        """Compare immutable labels only, including after expiry/closure.

        This receives no channel and consumes/releases no call, reply, cleanup
        or accounting state. The original serial controller remains mandatory.
        """
        if self._source_slot is None:
            from harness_guest_notice import parse_notice
        else:
            from harness_serial_control import parse_notice
        notice = parse_notice(payload)
        if (notice.scope_id != self._inputs.offer.guest.scope_id
                or notice.sequence != self._sequence):
            raise store.Refused('original call notice labels required')
        return notice

    def receive_response(self):
        """Receive bounded data once on this Call's frozen typed reply pipe.

        No caller FD, bytes, labels or new deadline; a reply supplies no usage,
        provider permission, process cleanup or VM outcome evidence.
        """
        from harness_guest_broker_response import receive_response
        return receive_response(self)

    @property
    def response_delivery(self):
        """Actual completed local write owner, inspectable after work/cleanup.

        None until original full delivery; this data grants no next work, guest
        consumption, original Node completion or source/accounting release.
        """
        with self._lock:
            return self._response_delivery

    @property
    def staged(self):
        self.check()
        return self._staged

    @property
    def certificate(self):
        self.check()
        return self._certificate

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
        except BaseException:
            self.close()
            raise

    def __exit__(self, *args):
        self.close()

    def __setattr__(self, name, value):
        raise AttributeError('guest broker call is read-only')

    def __delattr__(self, name):
        raise AttributeError('guest broker call is read-only')

    def __copy__(self):
        raise TypeError('guest broker call cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('guest broker call cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('guest broker call cannot be serialized')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('guest broker call cannot be extended')

    def __repr__(self):
        return '<GuestBrokerCall private original staged input>'
