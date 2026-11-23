"""Protected system-trust Responses call; original Node grants stay separate.

No current Worker selects this primitive. A trusted host caller must authorize
disclosure/spend and retain every original owner through actual child cleanup.
The fixed synthetic transport remains a separate, unchanged physical family.
"""

import threading
import time
from urllib.parse import urlsplit

import harness_inference_broker as broker
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_provider_credentials import CredentialLease, ValidatedRequest
from harness_provider_fixture import ENDPOINT as FIXTURE_ENDPOINT, HeldBytes, qualify_runtime
from harness_provider_profile import endpoint
from harness_provider_receipt import CompletedResponse
from harness_provider_response import AcceptedStream
from harness_provider_stdin import CredentialStdin
from harness_runtime_dependencies import Executable

OUTPUT_BYTES = 16384


class SystemRuntime:
    """Pinned provider executable with its own consumed version/backend query."""

    __slots__ = ('_curl', '_query')

    def __init__(self, work, *, deadline=None, cancel=None):
        if hasattr(self, '_curl'):
            raise TypeError('system runtime cannot be reinitialized')
        object.__setattr__(self, '_curl', Executable('provider-curl'))
        try:
            object.__setattr__(self, '_query', qualify_runtime(
                self._curl, work, deadline=deadline, cancel=cancel))
            self.check()
        except BaseException as error:
            try:
                self.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('system runtime query and cleanup failed',
                                         [error, cleanup]) from None
            raise

    @property
    def path(self):
        return self._curl.path

    def __setattr__(self, name, value):
        raise AttributeError('system runtime is read-only')

    def __delattr__(self, name):
        raise AttributeError('system runtime is read-only')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system runtime cannot be extended')

    def check(self):
        self._curl.check()

    def close(self):
        self._curl.close()

    def __enter__(self):
        return self

    def __exit__(self, kind, error, traceback):
        try:
            self.close()
        except BaseException as cleanup:
            if error is not None:
                raise BaseExceptionGroup('system runtime use and cleanup failed',
                                         [error, cleanup]) from None
            raise


def _arguments(runtime, body, target):
    # -q precedes every other option. The monitor clears ambient proxy, TLS and
    # curl variables and uses the original private work directory as HOME/TMPDIR.
    # Trust uses the pinned runtime's system defaults, never caller CA/route data.
    return [str(runtime.path), '-q', '--silent', '--show-error', '--globoff',
            '--noproxy', '*', '--proto', '=https', '--retry', '0',
            '--max-time', '30', '--connect-timeout', '2', '--tlsv1.3', '--tls-max', '1.3',
            '--http1.1', '--header', 'Content-Type: application/json', '--config', '-',
            '--data-binary', '@/dev/fd/' + str(body.fd), '--write-out',
            '\nRB_PROVIDER_META\n%{http_code}\n%{ssl_verify_result}\n%{num_redirects}\n%{content_type}\n',
            target]


class PreparedSystemCall:
    """One original protected request, consumed before checks or provider I/O.

    This is trusted host composition, not isolation from adversarial host Python.
    Preparation opens no key/child and supplies no Node or budget authority.
    The caller already owns the original just-in-time lease and runtime query.
    """

    __slots__ = ('_inputs', '_request', '_endpoint', '_request_bytes', '_output_limit',
                 '_used', '_lock', '_source_owner')

    def __init__(self, lease, source, runtime, body, work, *, _source_owner=None):
        if hasattr(self, '_inputs'):
            raise TypeError('prepared system call cannot be reinitialized')
        if (type(lease) is not CredentialLease or type(lease.request) is not ValidatedRequest
                or type(source) is not CredentialStdin or source.lease is not lease
                or type(runtime) is not SystemRuntime or type(body) is not HeldBytes
                or body.work is not work):
            raise store.Refused('original protected system inputs required')
        target = endpoint(lease.profile.settings.endpoint)
        if urlsplit(target).hostname == urlsplit(FIXTURE_ENDPOINT).hostname:
            raise store.Refused('explicit system provider profile required')
        if _source_owner is not None:
            from harness_system_worker_session import SystemWorkerSession
            if (type(_source_owner) is not SystemWorkerSession
                    or _source_owner._call is not None
                    or _source_owner.profile is not lease.profile
                    or _source_owner.request is not lease.request
                    or _source_owner.body is not body or _source_owner.work is not work
                    or _source_owner.lease is not lease or _source_owner.source is not source
                    or _source_owner.runtime is not runtime):
                raise store.Refused('actual original system source Session required')
        object.__setattr__(self, '_source_owner', _source_owner)
        object.__setattr__(self, '_inputs', (lease, source, runtime, body, work))
        object.__setattr__(self, '_request', lease.request)
        object.__setattr__(self, '_endpoint', target)
        object.__setattr__(self, '_request_bytes', len(lease.request.encoded))
        object.__setattr__(self, '_output_limit', broker.strict_json(lease.request.encoded)['max_output_tokens'])
        object.__setattr__(self, '_used', [False])
        object.__setattr__(self, '_lock', threading.Lock())
        self.check()

    def __setattr__(self, name, value):
        raise AttributeError('prepared system call is read-only')

    def __delattr__(self, name):
        raise AttributeError('prepared system call is read-only')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('prepared system call cannot be extended')

    def __copy__(self):
        raise TypeError('prepared system call cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('prepared system call cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('prepared system call cannot be serialized')

    def __repr__(self):
        return '<PreparedSystemCall private single-use association>'

    @property
    def request_bytes(self):
        return self._request_bytes

    @property
    def output_limit(self):
        return self._output_limit

    @property
    def response_limit(self):
        return OUTPUT_BYTES

    @property
    def used(self):
        """Consumption is not evidence of POST arrival or provider completion."""
        with self._lock:
            return self._used[0]

    def check(self):
        lease, source, runtime, body, work = self._inputs
        if (type(self) is not PreparedSystemCall or lease.request is not self._request
                or source.lease is not lease or body.work is not work
                or endpoint(lease.profile.settings.endpoint) != self._endpoint
                or body.expected != self._request.encoded):
            raise store.Refused('original prepared system request changed')
        if self._source_owner is not None:
            self._source_owner._check_input_binding()
            if (self._source_owner._call is not None and self._source_owner._call is not self
                    or self._source_owner.lease is not lease or self._source_owner.source is not source
                    or self._source_owner.runtime is not runtime):
                raise store.Refused('original system source Session association changed')
        lease.check()
        source.check()
        runtime.check()
        body.rewind()

    def dispatch_completed(self):
        """Use original stdin/body once; propagate actual CleanupPending intact.

        No response/process input is accepted. Refusals expose no raw provider
        diagnostics and never restart a possibly admitted attempt. The caller
        keeps the same owners alive until the original child cleanup is consumed.
        """
        with self._lock:
            if self._used[0]:
                raise store.Refused('prepared system call is already consumed')
            self._used[0] = True
        try:
            self.check()
            lease, source, runtime, body, work = self._inputs
            limits = monitor.Limits(2, 128 * 1024 * 1024,
                                    min(lease.deadline, time.monotonic() + 30),
                                    output_bytes=OUTPUT_BYTES)
            stdout, stderr, process = monitor._run(
                _arguments(runtime, body, self._endpoint), work, limits,
                strength='monitored', accounting_scope='trusted-direct-process',
                cancel=lease.cancel, _pass_fds=(body.fd,), _stdin_source=source,
                _before_spawn=self.check)
            self.check()
            accepted = AcceptedStream(lease, stdout, stderr, process)
            return CompletedResponse(accepted, lease), process
        except (store.Refused, OSError, TypeError, AttributeError):
            raise store.Refused('protected system provider call refused') from None
