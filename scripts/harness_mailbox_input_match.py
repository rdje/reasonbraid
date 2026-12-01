"""Read-only mailbox source lease/file comparison; no Node or key authority."""
from harness_guest_input_capsule import OpenedInputCapsule, source_pin
from harness_mailbox_call_wire import MailboxCallData
from harness_mailbox_request_inputs import MailboxValidatedRequest, _labels
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from harness_provider_profile import QualifiedProviderProfile


def _match_mailbox_request(capsule, *, profile, work, body, request, call):
    labels = _labels(call)  # A directly constructed dataclass is still untrusted.
    request.check(profile)
    if (labels != request._labels or call.scope_id != capsule.scope_id
            or call.sequence != capsule.sequence or call.work != work.relative
            or call.request_bytes != len(request.encoded)
            or body.work is not work or body.name != 'request.json'
            or body.expected != request.encoded
            or not work.relative.startswith(profile.settings.attempts + '/')
            or not work.still_named_by(profile.root)):
        raise store.Refused('original mailbox input association required')
    body.check()


def match_inputs(capsule, *, profile, work, body, certificate, request, call):
    """Compare actual received and opened sources, returning no permission.

    Keep every owner alive through the later actual consumer's cleanup. Call
    labels validate DATA only; original endpoint/Node/key/cut/grant binding is
    separate. This operation opens no key, launches nothing and claims no use.
    """
    if (type(capsule) is not OpenedInputCapsule
            or type(profile) is not QualifiedProviderProfile
            or type(work) is not store.Directory or type(body) is not HeldBytes
            or type(certificate) is not HeldBytes
            or type(request) is not MailboxValidatedRequest or request._system
            or type(call) is not MailboxCallData):
        raise store.Refused('actual protected mailbox source inputs required')
    with capsule._lock:
        capsule.check()
        _match_mailbox_request(capsule, profile=profile, work=work, body=body,
                               request=request, call=call)
        if certificate.work is not work or certificate.name != 'certificate.pem':
            raise store.Refused('original mailbox input association required')
        certificate.check()
        descriptors = (work.fd, body.fd, certificate.fd, profile.fd,
                       profile.directory.fd, profile.credential_directory.fd,
                       profile.attempts.fd, profile.root.fd)
        actual = tuple(source_pin(fd, role, profile.root.device)
                       for role, fd in enumerate(descriptors))
        if actual != capsule._pins:
            raise store.Refused('actual opened mailbox sources differ')
        # A successful comparison never recaptures a later source version.
        request.check(profile)
        body.check()
        certificate.check()
        capsule.check()
