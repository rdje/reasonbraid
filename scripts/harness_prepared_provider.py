"""Single-use exact fixed-fixture input association, not Node spending authority.

The caller keeps all original resources and CleanupPending custody alive. Actual
Node-owned control-channel grants and real-boundary admission remain separate.
"""

import threading

import harness_inference_broker as broker
import harness_private_store as store
import harness_provider_fixture as transport


class PreparedFixtureCall:
    """Frozen local input association with one consuming fixture attempt.

    This assumes trusted host code; it is no sandbox against adversarial code
    inside this process. It accepts no command/result/process dictionary.
    """

    __slots__ = ('_inputs', '_request', '_request_bytes', '_output_limit', '_used', '_lock')

    def __init__(self, lease, source, runtime, body, ca, port, work):
        if hasattr(self, '_inputs'):
            raise TypeError('prepared fixture binding cannot be reinitialized')
        transport.preflight(lease, source, runtime, body, ca, port, work)
        request = lease.request
        encoded = request.encoded
        value = broker.strict_json(encoded)
        object.__setattr__(self, '_inputs', (lease, source, runtime, body, ca, port, work))
        object.__setattr__(self, '_request', request)
        object.__setattr__(self, '_request_bytes', len(encoded))
        object.__setattr__(self, '_output_limit', value['max_output_tokens'])
        object.__setattr__(self, '_used', [False])
        object.__setattr__(self, '_lock', threading.Lock())

    def __setattr__(self, name, value):
        raise AttributeError('prepared fixture binding is read-only')

    def __delattr__(self, name):
        raise AttributeError('prepared fixture binding is read-only')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('prepared fixture binding cannot be extended')

    def __repr__(self):
        return '<PreparedFixtureCall private single-use association>'

    def __copy__(self):
        raise TypeError('prepared fixture binding cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('prepared fixture binding cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('prepared fixture binding cannot be serialized')

    @property
    def request_bytes(self):
        """Exact admitted input extent, data only; no usage or authority claim."""
        return self._request_bytes

    @property
    def output_limit(self):
        """Admitted request output bound, not measured provider consumption."""
        return self._output_limit

    @property
    def response_limit(self):
        return transport.OUTPUT_BYTES

    @property
    def used(self):
        """Whether this instance was consumed, not whether a POST reached a model."""
        with self._lock:
            return self._used[0]

    def check(self):
        if type(self) is not PreparedFixtureCall or self._inputs[0].request is not self._request:
            raise store.Refused('original prepared fixture request changed')
        transport.preflight(*self._inputs)

    def dispatch_completed(self):
        """Consume once before checks/I/O; every refusal keeps the instance used.

        Completion comes only from the existing fixed dispatch's original stream
        and lease. CleanupPending propagates unchanged; no retry or refund occurs.
        This is still a synthetic fixture primitive, not a Node grant/launcher.
        """
        if type(self) is not PreparedFixtureCall:
            raise store.Refused('exact prepared fixture binding required')
        with self._lock:
            if self._used[0]:
                raise store.Refused('prepared fixture call is already consumed')
            self._used[0] = True
        self.check()
        return transport.dispatch_completed(*self._inputs)
