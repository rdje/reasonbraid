"""Strict private staged-call labels; no channel, hold, grant or usage authority."""
from dataclasses import dataclass
import json
import re

from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_credentials import InputLimits
from harness_runtime_profile import relative_path
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES

FIELDS = frozenset({'protocol', 'kind', 'scope_id', 'sequence', 'work',
                    'request_bytes', 'output_tokens', 'request_sha256'})


@dataclass(frozen=True, slots=True, repr=False)
class GuestCallOffer:
    scope_id: str
    sequence: int
    work: str
    request_bytes: int
    output_tokens: int
    request_sha256: str

    def __repr__(self):
        return '<GuestCallOffer private staged-call labels>'


def parse_offer(data):
    """Decode bounded metadata only; a digest authenticates no original sender."""
    try:
        if type(data) is not bytes or not 0 < len(data) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded staged-call metadata required')
        value = strict_json(data)
        if (type(value) is not dict or set(value) != FIELDS
                or type(value['protocol']) is not int or value['protocol'] != 2
                or type(value['kind']) is not str or value['kind'] != 'guest_call'
                or type(value['scope_id']) is not str
                or not IDENTIFIER.fullmatch(value['scope_id'])
                or type(value['sequence']) is not int
                or not 1 <= value['sequence'] <= 2**63-1
                or type(value['work']) is not str
                or type(value['request_bytes']) is not int
                or not 1 <= value['request_bytes'] <= InputLimits.max_request_bytes
                or type(value['output_tokens']) is not int
                or not 1 <= value['output_tokens'] <= InputLimits.max_output_tokens
                or type(value['request_sha256']) is not str
                or not re.fullmatch(r'[0-9a-f]{64}', value['request_sha256'])):
            raise store.Refused('fixed staged-call labels required')
        relative_path(value['work'])
        return GuestCallOffer(*(value[name] for name in
                                ('scope_id', 'sequence', 'work', 'request_bytes',
                                 'output_tokens', 'request_sha256')))
    except (store.Refused, ValueError, TypeError):
        raise store.Refused('private guest call offer refused') from None


def encode_offer(scope_id, sequence, work, request_bytes, output_tokens, request_sha256):
    """Encode validated data with a four-byte length; this neither sends nor spends.

    Original GuestRequestInput.offer_frame derives metadata from held sources.
    Raw labels supplied here carry no original-source or freshness proof.
    """
    try:
        payload = json.dumps({'protocol': 2, 'kind': 'guest_call', 'scope_id': scope_id,
                              'sequence': sequence, 'work': work, 'request_bytes': request_bytes,
                              'output_tokens': output_tokens, 'request_sha256': request_sha256},
                             separators=(',', ':'), allow_nan=False).encode('ascii')
        parse_offer(payload)
        return len(payload).to_bytes(4, 'big') + payload
    except (store.Refused, ValueError, TypeError, OverflowError):
        raise store.Refused('private guest call encoding refused') from None
