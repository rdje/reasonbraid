"""Exact mailbox request validation for private source preparation, not Node authority."""
import hashlib
import json

from harness_inference_broker import strict_json
from harness_mailbox_call_wire import MailboxCallData, call_frame
from harness_mailbox_input import MAX_MAILBOX_BYTES
from harness_mailbox_provider import MODEL, MAX_REQUEST_BYTES, validate_mailbox_body
import harness_private_store as store
from harness_provider_input import MAX_ITEMS
from harness_provider_profile import QualifiedProviderProfile

CALL_FIELDS = ('scope_id', 'sequence', 'work', 'request_bytes', 'output_tokens',
               'request_sha256', 'input_sha256')


def _labels(call):
    if type(call) is not MailboxCallData:
        raise ValueError()
    # Validate even directly constructed dataclass DATA. These labels never
    # replace actual received Call/FD custody, source matching or a Node grant.
    return call_frame({'protocol': 5, 'kind': 'guest_mailbox_call',
                       **{name: getattr(call, name) for name in CALL_FIELDS}})


def _validate(profile, raw, call, *, system):
    labels = _labels(call)
    if (type(raw) is not bytes or not 1 <= len(raw) <= MAX_REQUEST_BYTES
            or len(raw) != call.request_bytes
            or hashlib.sha256(raw).hexdigest() != call.request_sha256
            or (not system and profile.settings.model != MODEL)):
        raise ValueError()
    body = strict_json(raw)
    if (type(body) is not dict or body.get('model') != profile.settings.model
            or type(body.get('max_output_tokens')) is not int
            or body['max_output_tokens'] != call.output_tokens):
        raise ValueError()
    items = body.get('input')
    if type(items) is not list or not 1 <= len(items) <= MAX_ITEMS:
        raise ValueError()
    final = None
    for item in items:
        if (type(item) is dict and item.get('type', 'message') == 'message'
                and item.get('role') == 'user'):
            final = item.get('content')
    if (type(final) is not list or len(final) != 1 or type(final[0]) is not dict
            or set(final[0]) != {'type', 'text'} or final[0]['type'] != 'input_text'
            or type(final[0]['text']) is not str
            or not 1 <= len(final[0]['text']) <= MAX_MAILBOX_BYTES):
        raise ValueError()
    original = final[0]['text'].encode('utf-8')
    if hashlib.sha256(original).hexdigest() != call.input_sha256:
        raise ValueError()
    validate_mailbox_body(body, original)
    shadow = json.dumps(body, ensure_ascii=False, separators=(',', ':'),
                        allow_nan=False).encode('utf-8')
    if not 1 <= len(shadow) <= MAX_REQUEST_BYTES:
        raise ValueError()
    return labels, shadow


class MailboxValidatedRequest:
    """Read-only physical request bound to an actual protected profile.

    Encoded is the exact raw request, including its original JSON spelling.
    The separate decoded shadow is only for key-reflection checks, never a
    replacement body. Call labels/digests validate DATA; original receive,
    matching FD leases/current admission and once dispatch remain external.
    """
    __slots__ = ('_profile', '_profile_sha256', '_encoded', '_body_sha256',
                 '_call', '_labels', '_reflection_shadow', '_system')

    def __init__(self, profile, raw, call):
        self._bind(profile, raw, call, system=False)

    @classmethod
    def for_system_profile(cls, profile, raw, call):
        """Bind the required body model to the original protected system profile."""
        request = object.__new__(cls)
        request._bind(profile, raw, call, system=True)
        return request

    def _bind(self, profile, raw, call, *, system):
        try:
            if hasattr(self, '_profile') or type(profile) is not QualifiedProviderProfile:
                raise ValueError()
            profile.check()
            labels, shadow = _validate(profile, raw, call, system=system)
            for name, value in (('_profile', profile), ('_profile_sha256', profile.sha256),
                                ('_encoded', raw), ('_body_sha256', hashlib.sha256(raw).digest()),
                                ('_call', call), ('_labels', labels), ('_reflection_shadow', shadow),
                                ('_system', system)):
                object.__setattr__(self, name, value)
            profile.check()
        except (ValueError, TypeError, AttributeError, OSError, UnicodeError,
                OverflowError, RecursionError):
            raise store.Refused('physical mailbox request inputs refused') from None

    @property
    def profile(self):
        return self._profile

    @property
    def profile_sha256(self):
        return self._profile_sha256

    @property
    def encoded(self):
        return self._encoded

    def check(self, profile):
        try:
            if (type(profile) is not QualifiedProviderProfile or profile is not self._profile
                    or profile.sha256 != self._profile_sha256
                    or type(self._encoded) is not bytes
                    or hashlib.sha256(self._encoded).digest() != self._body_sha256):
                raise ValueError()
            profile.check()
            labels, shadow = _validate(profile, self._encoded, self._call, system=self._system)
            if labels != self._labels or shadow != self._reflection_shadow:
                raise ValueError()
            profile.check()
        except (ValueError, TypeError, AttributeError, OSError, UnicodeError,
                OverflowError, RecursionError):
            raise store.Refused('physical mailbox request inputs refused') from None

    def __setattr__(self, name, value):
        raise AttributeError('physical mailbox request is read-only')

    def __delattr__(self, name):
        raise AttributeError('physical mailbox request is read-only')

    def __copy__(self):
        raise TypeError('physical mailbox request cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('physical mailbox request cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('physical mailbox request cannot be serialized')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('physical mailbox request cannot be extended')

    def __repr__(self):
        return '<MailboxValidatedRequest private raw bytes; no original Node grant>'
