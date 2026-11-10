"""Bounded protocol5 Call DATA; no receive, source or spending custody."""
from dataclasses import dataclass
import json
import re

from harness_inference_broker import strict_json
from harness_mailbox_input_wire import IDENTIFIER, MAX_FRAME_BYTES
import harness_private_store as store
from harness_runtime_profile import relative_path

MAX_CALLS = 8
MAX_REQUEST_BYTES = 2 * 1024 * 1024
MAX_OUTPUT_TOKENS = 2048
FIELDS = frozenset({'protocol', 'kind', 'scope_id', 'sequence', 'work',
                    'request_bytes', 'output_tokens', 'request_sha256', 'input_sha256'})
DIGEST = re.compile(r'[0-9a-f]{64}\Z')


@dataclass(frozen=True, slots=True, repr=False)
class MailboxCallData:
    scope_id: str
    sequence: int
    work: str
    request_bytes: int
    output_tokens: int
    request_sha256: str
    input_sha256: str

    def __repr__(self):
        return '<MailboxCallData untrusted labels; no received Call>'


def _value(value):
    if (type(value) is not dict or len(value) != len(FIELDS) or set(value) != FIELDS
            or type(value['protocol']) is not int or value['protocol'] != 5
            or value['kind'] != 'guest_mailbox_call'
            or type(value['scope_id']) is not str
            or IDENTIFIER.fullmatch(value['scope_id']) is None):
        raise ValueError()
    for field, maximum in (('sequence', MAX_CALLS), ('request_bytes', MAX_REQUEST_BYTES),
                           ('output_tokens', MAX_OUTPUT_TOKENS)):
        if type(value[field]) is not int or not 1 <= value[field] <= maximum:
            raise ValueError()
    relative_path(value['work'])
    for field in ('request_sha256', 'input_sha256'):
        if type(value[field]) is not str or DIGEST.fullmatch(value[field]) is None:
            raise ValueError()
    return MailboxCallData(*(value[field] for field in
        ('scope_id', 'sequence', 'work', 'request_bytes', 'output_tokens',
         'request_sha256', 'input_sha256')))


def parse_call(data):
    """Decode one already bounded payload, excluding its length prefix.

    Valid labels do not authenticate the sender, original input/request files,
    current admission or actual receipt. This opens and sends nothing.
    """
    try:
        if type(data) is not bytes or not 1 <= len(data) <= MAX_FRAME_BYTES:
            raise ValueError()
        return _value(strict_json(data))
    except (ValueError, TypeError, UnicodeError, OverflowError):
        raise store.Refused('bounded mailbox Call data refused') from None


def call_frame(value):
    """Encode validated labels only; no write, Call/source owner or dispatch."""
    try:
        _value(value)  # Reject unbounded fields before allocating encoded JSON.
        payload = json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')
        if not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise ValueError()
    except (ValueError, TypeError, UnicodeError, OverflowError, RecursionError):
        raise store.Refused('bounded mailbox Call data refused') from None
    return len(payload).to_bytes(4, 'big') + payload
