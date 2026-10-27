"""Protected fixture worker inputs and cleanup custody; no launcher or grant."""
from contextlib import ExitStack
import json
import time

from harness_inference_broker import strict_json
import harness_monitored_worker as monitor
from harness_prepared_provider import PreparedFixtureCall
import harness_private_store as store
from harness_provider_credentials import CredentialLease, ValidatedRequest, guard
import harness_provider_fixture as transport
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_stdin import CredentialStdin
from harness_runtime_dependencies import PublicCommandCleanupPending
from harness_runtime_profile import relative_path
from harness_worker_runtime import WorkerPythonRuntime


class FixtureWorkerSession:
    """Own original protected sources until context cleanup actually finishes.

    Host operator paths are configuration, not guest selectors. Construction
    queries fixed public runtimes and reads the protected key after validation;
    it performs no provider dispatch. Optional capsule binding precedes both.
    A prepared call is still a fixture primitive, not permission from a Node.
    """

    def __init__(self, profile_relative, work_relative, port, *, deadline, cancel=None,
                 input_capsule=None, call_offer=None):
        self._stack = ExitStack()
        self._call = None
        self._closed = False
        self.deadline, self.cancel = deadline, cancel
        self._input_capsule, self._call_offer = input_capsule, call_offer
        try:
            guard(deadline, cancel)
            if input_capsule is not None or call_offer is not None:
                from harness_guest_call import GuestCallOffer
                from harness_guest_input_capsule import OpenedInputCapsule
                if type(input_capsule) is not OpenedInputCapsule or type(call_offer) is not GuestCallOffer:
                    raise store.Refused('paired original input capsule and call labels required')
            relative_path(profile_relative); relative_path(work_relative)
            if type(port) is not int or not 1 <= port <= 65535:
                raise store.Refused('fixed loopback fixture port required')
            self.profile = self._stack.enter_context(QualifiedProviderProfile(profile_relative))
            if (self.profile.settings.endpoint != transport.ENDPOINT
                    or not work_relative.startswith(self.profile.settings.attempts + '/')):
                raise store.Refused('fixed fixture and original attempt work required')
            root = self._stack.enter_context(store.Directory.root())
            self.work = self._stack.enter_context(root.walk(work_relative, private=True))
            raw = self.work.read_file('request.json', maximum=2*1024*1024)
            frame = json.dumps({'version': 1, 'method': 'POST', 'path': '/v1/responses',
                                'body': strict_json(raw)}).encode()
            self.request = ValidatedRequest(self.profile, frame)
            if raw != self.request.encoded:
                raise store.Refused('canonical original fixture request required')
            certificate = self.work.read_file('certificate.pem', maximum=4096)
            if not certificate.startswith(b'-----BEGIN CERTIFICATE-----'):
                raise store.Refused('fixed fixture certificate required')
            self.body = self._stack.enter_context(transport.HeldBytes(self.work, 'request.json', raw,
                                                                     maximum=2*1024*1024))
            self.ca = self._stack.enter_context(transport.HeldBytes(self.work, 'certificate.pem', certificate,
                                                                   maximum=4096))
            # Explicit source-bound preparation refuses before public runtime
            # queries or any key read. Legacy fixture construction is unchanged.
            self._check_input_binding()
            self.python = self._stack.enter_context(WorkerPythonRuntime(
                self.work, deadline=min(deadline, time.monotonic()+5), cancel=cancel))
            self.runtime = self._stack.enter_context(transport.FixtureRuntime(
                self.work, deadline=deadline, cancel=cancel))
            guard(deadline, cancel)
            self._check_input_binding()
            self.lease = self._stack.enter_context(CredentialLease(self.profile, self.request,
                                                                  deadline=deadline, cancel=cancel))
            self.source = self._stack.enter_context(CredentialStdin(self.lease))
            self._call = PreparedFixtureCall(self.lease, self.source, self.runtime, self.body, self.ca,
                                             port, self.work)
            self.check()
        except monitor.CleanupPending as pending:
            try:
                self._finish_pending(pending)
            finally:
                self.close()
            raise store.Refused('fixed worker preparation had uncertain cleanup') from None
        except (store.Refused, OSError, TypeError, ValueError):
            self.close()
            raise store.Refused('protected worker inputs refused') from None
        except BaseException:
            self.close()
            raise

    def _finish_pending(self, pending):
        # The original monitored exception supplies this child. Its diagnostic
        # dictionary is never interpreted as origin, usage or cleanup proof.
        owner = PublicCommandCleanupPending(pending.child, self.work)
        owner.finish_before_unwind()

    def check(self):
        if self._closed or self._call is None:
            raise store.Refused('closed worker input session')
        guard(self.deadline, self.cancel)
        self._check_input_binding()
        self.python.check()
        self._call.check()

    def _check_input_binding(self):
        if self._input_capsule is not None:
            self._input_capsule.match_inputs(profile=self.profile, work=self.work,
                body=self.body, certificate=self.ca, request=self.request, offer=self._call_offer)

    @property
    def call(self):
        self.check()
        return self._call

    def close(self):
        self._closed = True
        self._stack.close()

    def __repr__(self):
        return '<FixtureWorkerSession private protected inputs>'

    def __enter__(self):
        self.check()
        return self

    def __exit__(self, kind, error, traceback):
        if isinstance(error, monitor.CleanupPending):
            try:
                self._finish_pending(error)
            finally:
                self.close()
            raise store.Refused('fixed worker transport had uncertain cleanup') from None
        self.close()
