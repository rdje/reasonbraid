"""Compare received source leases with actual opened producer inputs, not labels."""
import hashlib

from harness_guest_call import GuestCallOffer, encode_offer
from harness_guest_input_capsule import OpenedInputCapsule, source_pin
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_credentials import ValidatedRequest
from harness_provider_fixture import HeldBytes
from harness_provider_profile import QualifiedProviderProfile


def match_inputs(capsule, *, profile, work, body, certificate, request, offer):
    """Read-only comparison; no key/query/once/hold/dispatch/cleanup authority.

    The trusted caller retains all supplied owners through its actual consumer's
    cleanup. A later fixed bridge establishes source origin; an offer is data.
    """
    if (type(capsule) is not OpenedInputCapsule or type(profile) is not QualifiedProviderProfile
            or type(work) is not store.Directory or type(body) is not HeldBytes
            or type(certificate) is not HeldBytes or type(request) is not ValidatedRequest
            or type(offer) is not GuestCallOffer):
        raise store.Refused('actual protected producer inputs required')
    # A public dataclass constructor is not a schema validator or authority.
    encode_offer(offer.scope_id, offer.sequence, offer.work, offer.request_bytes,
                 offer.output_tokens, offer.request_sha256)
    with capsule._lock:
        capsule.check()
        request.check(profile)
        if (body.work is not work or certificate.work is not work
                or body.name != 'request.json' or certificate.name != 'certificate.pem'
                or body.expected != request.encoded
                or not work.relative.startswith(profile.settings.attempts+'/')
                or not work.still_named_by(profile.root)):
            raise store.Refused('original protected input association required')
        body.check()
        certificate.check()
        descriptors = (work.fd, body.fd, certificate.fd, profile.fd,
                       profile.directory.fd, profile.credential_directory.fd,
                       profile.attempts.fd, profile.root.fd)
        actual = tuple(source_pin(fd, role, profile.root.device)
                       for role, fd in enumerate(descriptors))
        if actual != capsule._pins:
            raise store.Refused('actual opened producer sources differ')
        if (offer.scope_id != capsule.scope_id or offer.sequence != capsule.sequence
                or offer.work != work.relative or offer.request_bytes != len(request.encoded)
                or offer.output_tokens != strict_json(request.encoded)['max_output_tokens']
                or offer.request_sha256 != hashlib.sha256(request.encoded).hexdigest()):
            raise store.Refused('exact original input labels required')
        # Do not let a successful comparison recapture later changed sources.
        request.check(profile)
        body.check()
        certificate.check()
        capsule.check()
