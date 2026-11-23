"""Match seven actual protected system inputs; labels confer no Node permission."""
import hashlib

from harness_guest_call import GuestCallOffer, encode_offer
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_credentials import ValidatedRequest
from harness_provider_fixture import HeldBytes
from harness_provider_profile import QualifiedProviderProfile
from harness_system_input_capsule import OpenedSystemInputCapsule
from harness_system_input_wire import source_pin


def match_inputs(capsule, *, profile, work, body, request, offer):
    """Compare original opened objects and finite labels, before keys/queries.

    Returns None, never an origin, launch, cleanup or spending certificate. The
    caller retains every actual owner through its original consumer's cleanup.
    """
    if (type(capsule) is not OpenedSystemInputCapsule or type(profile) is not QualifiedProviderProfile
            or type(work) is not store.Directory or type(body) is not HeldBytes
            or type(request) is not ValidatedRequest or type(offer) is not GuestCallOffer):
        raise store.Refused('actual protected system producer inputs required')
    encode_offer(offer.scope_id, offer.sequence, offer.work, offer.request_bytes,
                 offer.output_tokens, offer.request_sha256)
    with capsule._lock:
        capsule.check()
        request.check(profile)
        if (body.work is not work or body.name != 'request.json' or body.expected != request.encoded
                or not work.relative.startswith(profile.settings.attempts + '/')
                or not work.still_named_by(profile.root)):
            raise store.Refused('original system input association required')
        body.check()
        descriptors = (work.fd, body.fd, profile.fd, profile.directory.fd,
                       profile.credential_directory.fd, profile.attempts.fd, profile.root.fd)
        actual = tuple(source_pin(fd, role, profile.root.device) for role, fd in enumerate(descriptors))
        if actual != capsule._pins:
            raise store.Refused('actual opened system sources differ')
        if (offer.scope_id != capsule.scope_id or offer.sequence != capsule.sequence
                or offer.work != work.relative or offer.request_bytes != len(request.encoded)
                or offer.output_tokens != strict_json(request.encoded)['max_output_tokens']
                or offer.request_sha256 != hashlib.sha256(request.encoded).hexdigest()):
            raise store.Refused('exact original system input labels required')
        request.check(profile)
        body.check()
        capsule.check()
