"""Compare seven held system mailbox inputs before any header or execution."""
from harness_mailbox_call_wire import MailboxCallData
from harness_mailbox_input_match import _match_mailbox_request
from harness_mailbox_request_inputs import MailboxValidatedRequest
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from harness_provider_profile import QualifiedProviderProfile
from harness_system_input_capsule import OpenedSystemInputCapsule
from harness_system_input_wire import source_pin


def match_system_inputs(capsule, *, profile, work, body, request, call):
    """Compare exact system leases and the complete original mailbox request."""
    if (type(capsule) is not OpenedSystemInputCapsule
            or type(profile) is not QualifiedProviderProfile
            or type(work) is not store.Directory or type(body) is not HeldBytes
            or type(request) is not MailboxValidatedRequest or not request._system
            or type(call) is not MailboxCallData):
        raise store.Refused('actual protected system mailbox inputs required')
    with capsule._lock:
        capsule.check()
        _match_mailbox_request(capsule, profile=profile, work=work, body=body,
                               request=request, call=call)
        descriptors = (work.fd, body.fd, profile.fd, profile.directory.fd,
                       profile.credential_directory.fd, profile.attempts.fd, profile.root.fd)
        actual = tuple(source_pin(fd, role, profile.root.device)
                       for role, fd in enumerate(descriptors))
        if actual != capsule._pins:
            raise store.Refused('actual opened system mailbox sources differ')
        request.check(profile)
        body.check()
        capsule.check()
