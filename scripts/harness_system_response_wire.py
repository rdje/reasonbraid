"""Closed system response metadata DATA; neither body admission nor Node proof."""
from dataclasses import dataclass
import json

from harness_inference_broker import strict_json
import harness_private_store as store
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES

# Same finite source-response ceiling as the existing public response contract.
# This DATA-only wire does not import either consuming producer Session.
MAX_RESPONSE_BYTES = 1024 * 1024
FIELDS = frozenset(('protocol', 'kind', 'scope_id', 'sequence', 'response_bytes'))


@dataclass(frozen=True, slots=True, repr=False)
class SystemResponseMetadata:
    scope_id: str
    sequence: int
    response_bytes: int

    def __repr__(self):
        return '<SystemResponseMetadata bounded private labels>'


def parse_metadata(payload, *, scope_id, sequence):
    try:
        if (type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES
                or type(scope_id) is not str or not IDENTIFIER.fullmatch(scope_id)
                or type(sequence) is not int or not 1 <= sequence <= 2**63-1):
            raise store.Refused('bounded system response metadata required')
        row = strict_json(payload)
        if (type(row) is not dict or set(row) != FIELDS
                or type(row['protocol']) is not int or row['protocol'] != 1
                or row['kind'] != 'system_source_response'
                or type(row['scope_id']) is not str or row['scope_id'] != scope_id
                or type(row['sequence']) is not int or row['sequence'] != sequence
                or type(row['response_bytes']) is not int
                or not 0 < row['response_bytes'] <= MAX_RESPONSE_BYTES):
            raise store.Refused('exact bounded system response labels required')
        return SystemResponseMetadata(scope_id, sequence, row['response_bytes'])
    except (store.Refused, ValueError, TypeError, OverflowError):
        raise store.Refused('private system response metadata refused') from None


def encode_metadata(scope_id, sequence, response_bytes):
    """Encode labels only, not body/custody/dispatch/cleanup/accounting proof."""
    try:
        payload = json.dumps({'protocol': 1, 'kind': 'system_source_response',
                              'scope_id': scope_id, 'sequence': sequence,
                              'response_bytes': response_bytes},
                             separators=(',', ':'), allow_nan=False).encode('ascii')
        parse_metadata(payload, scope_id=scope_id, sequence=sequence)
        return len(payload).to_bytes(4, 'big') + payload
    except (ValueError, TypeError, OverflowError):
        raise store.Refused('private system response encoding refused') from None
