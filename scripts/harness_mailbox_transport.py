"""Once fixed synthetic TLS mailbox transport; physical custody is no Node grant."""
from dataclasses import replace
import threading
import time

import harness_monitored_worker as monitor
from harness_mailbox_provider import MAX_RESPONSE_BYTES
from harness_mailbox_request_inputs import MailboxValidatedRequest
import harness_private_store as store
from harness_provider_credentials import CredentialLease
import harness_provider_fixture as transport
from harness_provider_receipt import CompletedResponse
from harness_provider_response import AcceptedStream, MAX_METADATA_BYTES, MAX_DIAGNOSTIC_BYTES
from harness_runtime_dependencies import PublicCommandCleanupPending

# Combined private capture bound; response/metadata/empty-stderr admission below
# still applies separately. The generic monitored command keeps its16KiB cap.
OUTPUT_BYTES = MAX_RESPONSE_BYTES + MAX_METADATA_BYTES + MAX_DIAGNOSTIC_BYTES


def _admit(arguments, limits, strength, accounting_scope, cancel):
    if (type(limits) is not monitor.Limits or type(limits.output_bytes) is not int
            or limits.output_bytes != OUTPUT_BYTES):
        raise store.Refused('fixed bounded mailbox output capture required')
    # Reuse every existing host/CPU/memory/time/argv/cancel admission rule, with
    # only this fixed private output family taking the larger capture bound.
    monitor.admit(arguments, replace(limits, output_bytes=16384),
                  strength, accounting_scope, cancel)


class MailboxPreparedFixtureCall:
    """Actual raw-body/key/stdin/CA/runtime association, consumed before I/O.

    The trusted caller retains every input through this synchronous operation.
    Pending actual native cleanup is consumed before unwind. No result/process
    dictionary, command, replacement deadline or original Node owner is accepted.
    Current original source/Node admission and a once grant remain separate.
    """
    __slots__ = ('_inputs', '_request', '_used', '_lock', '_errors', '_process')

    def __init__(self, lease, source, runtime, body, ca, port, work):
        if hasattr(self, '_inputs'):
            raise TypeError('mailbox fixture call cannot be reinitialized')
        if type(lease) is not CredentialLease or type(lease.request) is not MailboxValidatedRequest:
            raise store.Refused('physical mailbox request required')
        transport.preflight(lease, source, runtime, body, ca, port, work)
        for name, value in (('_inputs', (lease, source, runtime, body, ca, port, work)),
                            ('_request', lease.request), ('_used', [False]),
                            ('_lock', threading.Lock()), ('_errors', []), ('_process', None)):
            object.__setattr__(self, name, value)

    def check(self):
        if (type(self) is not MailboxPreparedFixtureCall
                or self._inputs[0].request is not self._request
                or type(self._request) is not MailboxValidatedRequest):
            raise store.Refused('original physical mailbox request changed')
        transport.preflight(*self._inputs)

    @property
    def used(self):
        with self._lock:
            return self._used[0]

    @property
    def private_causes(self):
        return tuple(self._errors)

    @property
    def process_data(self):
        """Actual native operation's retained DATA, never a supplied proof."""
        import copy
        return copy.deepcopy(self._process)

    def dispatch_completed(self):
        if type(self) is not MailboxPreparedFixtureCall:
            raise store.Refused('exact physical mailbox fixture call required')
        with self._lock:
            if self._used[0]:
                raise store.Refused('mailbox fixture call already consumed')
            self._used[0] = True
        lease, source, runtime, body, ca, port, work = self._inputs
        try:
            self.check()
            arguments = transport.preflight(*self._inputs)
            limits = monitor.Limits(2, 128*1024*1024, min(lease.deadline, time.monotonic()+6),
                                    output_bytes=OUTPUT_BYTES)
            try:
                stdout, stderr, process = monitor._run(arguments, work, limits,
                    strength='monitored', accounting_scope='trusted-direct-process',
                    cancel=lease.cancel, _pass_fds=(body.fd, ca.fd), _stdin_source=source,
                    _admission=_admit, _before_spawn=self.check, _errors=self._errors)
            except monitor.CleanupPending as pending:
                # Hold this exact key/body/source tuple until the actual native
                # child cleanup finishes. Never substitute a receipt dictionary.
                if not any(prior is pending for prior in self._errors):
                    self._errors.append(pending)
                owner = PublicCommandCleanupPending(pending.child, work, errors=pending.errors)
                owner.finish_before_unwind()
                raise store.Refused('mailbox native transport cleanup was pending') from None
            object.__setattr__(self, '_process', process)
            self.check()
            accepted = AcceptedStream(lease, stdout, stderr, process)
            return CompletedResponse(accepted, lease)
        except BaseException as error:
            if not any(prior is error for prior in self._errors):
                self._errors.append(error)
            raise

    def __setattr__(self, name, value):
        raise AttributeError('mailbox fixture call is read-only')

    def __delattr__(self, name):
        raise AttributeError('mailbox fixture call is read-only')

    def __copy__(self):
        raise TypeError('mailbox fixture call cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('mailbox fixture call cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('mailbox fixture call cannot be serialized')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox fixture call cannot be extended')

    def __repr__(self):
        return '<MailboxPreparedFixtureCall private once synthetic TLS; no Node grant>'
