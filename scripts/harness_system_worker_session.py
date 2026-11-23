"""Protected seven-source system producer Session; no Node or launch grant."""
from contextlib import ExitStack
import json
import threading
import time
from urllib.parse import urlsplit

from harness_guest_call import GuestCallOffer
from harness_inference_broker import strict_json
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_provider_credentials import CredentialLease, ValidatedRequest, guard
from harness_provider_fixture import ENDPOINT as FIXTURE_ENDPOINT, HeldBytes
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_stdin import CredentialStdin
from harness_provider_system import PreparedSystemCall, SystemRuntime
from harness_runtime_dependencies import PublicCommandCleanupPending
from harness_runtime_profile import relative_path
from harness_system_input_capsule import OpenedSystemInputCapsule, _SystemOwner
from harness_worker_runtime import WorkerPythonRuntime


def _pending(error):
    if isinstance(error, (monitor.CleanupPending, PublicCommandCleanupPending)):
        yield error
    elif isinstance(error, BaseExceptionGroup):
        for item in error.exceptions:
            yield from _pending(item)


class SystemWorkerSession(_SystemOwner):
    """Retain actual producer sources through original pending child cleanup.

    Received source custody is mandatory and matched before runtime queries or
    key access. Construction reads a just-in-time key after validation, without
    provider dispatch. The trusted caller separately supplies original Node and
    spending authority, keeps the capsule outermost and joins every consumer.
    """
    __slots__ = ('_stack', '_closed', '_call', '_capsule', '_offer', 'deadline', 'cancel',
                 'profile', 'work', 'request', 'body', 'python', 'runtime', 'lease', 'source')

    def __init__(self, profile_relative, work_relative, *, deadline, cancel,
                 input_capsule, call_offer):
        if hasattr(self, '_stack'):
            raise TypeError('system producer Session cannot be reinitialized')
        for name, value in (('_stack', ExitStack()), ('_closed', False), ('_call', None),
                            ('_capsule', input_capsule), ('_offer', call_offer),
                            ('deadline', deadline), ('cancel', cancel)):
            object.__setattr__(self, name, value)
        try:
            if type(cancel) is not threading.Event:
                raise store.Refused('original system producer cancellation Event required')
            guard(deadline, cancel)
            if (type(input_capsule) is not OpenedSystemInputCapsule
                    or type(call_offer) is not GuestCallOffer):
                raise store.Refused('actual system source capsule and fixed call DATA required')
            input_capsule.check()
            relative_path(profile_relative)
            relative_path(work_relative)
            profile = self._stack.enter_context(QualifiedProviderProfile(profile_relative))
            object.__setattr__(self, 'profile', profile)
            if (urlsplit(profile.settings.endpoint).hostname == urlsplit(FIXTURE_ENDPOINT).hostname
                    or not work_relative.startswith(profile.settings.attempts + '/')):
                raise store.Refused('explicit system profile and original attempt required')
            root = self._stack.enter_context(store.Directory.root())
            work = self._stack.enter_context(root.walk(work_relative, private=True))
            object.__setattr__(self, 'work', work)
            raw = work.read_file('request.json', maximum=2*1024*1024)
            frame = json.dumps({'version': 1, 'method': 'POST', 'path': '/v1/responses',
                                'body': strict_json(raw)}).encode()
            request = ValidatedRequest(profile, frame)
            object.__setattr__(self, 'request', request)
            if raw != request.encoded:
                raise store.Refused('canonical original system request required')
            body = self._stack.enter_context(HeldBytes(work, 'request.json', raw, maximum=2*1024*1024))
            object.__setattr__(self, 'body', body)
            self._check_input_binding()
            python = self._stack.enter_context(WorkerPythonRuntime(
                work, deadline=min(deadline, time.monotonic()+5), cancel=cancel))
            object.__setattr__(self, 'python', python)
            self._check_input_binding()
            runtime = self._stack.enter_context(SystemRuntime(work, deadline=deadline, cancel=cancel))
            object.__setattr__(self, 'runtime', runtime)
            self._check_input_binding()
            lease = self._stack.enter_context(CredentialLease(profile, request, deadline=deadline, cancel=cancel))
            object.__setattr__(self, 'lease', lease)
            source = self._stack.enter_context(CredentialStdin(lease))
            object.__setattr__(self, 'source', source)
            call = PreparedSystemCall(lease, source, runtime, body, work, _source_owner=self)
            object.__setattr__(self, '_call', call)
            self.check()
        except BaseException as error:
            self._unwind(error)
            raise

    def _check_input_binding(self):
        if self._closed:
            raise store.Refused('closed system producer Session')
        guard(self.deadline, self.cancel)
        self._capsule.match_inputs(profile=self.profile, work=self.work, body=self.body,
                                   request=self.request, offer=self._offer)
        guard(self.deadline, self.cancel)

    def check(self):
        if self._closed or self._call is None:
            raise store.Refused('closed system producer Session')
        self._check_input_binding()
        self.python.check()
        self._call.check()

    @property
    def call(self):
        self.check()
        return self._call

    def _unwind(self, error):
        """Resolve original child owners before any protected scope closes."""
        failures = [error]
        pending = list(_pending(error))
        owners = {}
        # Prefer an existing public cleanup owner, preserving its prior causes.
        for item in pending:
            if isinstance(item, PublicCommandCleanupPending):
                owners[id(item.child)] = item
        for item in pending:
            if id(item.child) not in owners:
                owners[id(item.child)] = PublicCommandCleanupPending(item.child, self.work)
        for owner in owners.values():
            try:
                owner.finish_before_unwind()
            except BaseException as cleanup:
                if cleanup is not error:
                    failures.append(cleanup)
        try:
            self.close()
        except BaseException as cleanup:
            failures.append(cleanup)
        if pending:
            failures.append(store.Refused('system producer had uncertain child cleanup'))
        if len(failures) > 1:
            raise BaseExceptionGroup('system producer use and cleanup failures', failures) from None

    def close(self):
        if self._closed:
            return
        object.__setattr__(self, '_closed', True)
        self._stack.close()

    def __enter__(self):
        try:
            self.check()
            return self
        except BaseException as error:
            self._unwind(error)
            raise

    def __exit__(self, kind, error, traceback):
        if error is None:
            self.close()
        else:
            self._unwind(error)
        return False

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system producer Session cannot be extended')

    def __repr__(self):
        return '<SystemWorkerSession private protected sources>'
