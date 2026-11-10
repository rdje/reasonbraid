"""Bounded protocol5 execution-publication DATA, never original Node authority."""
from dataclasses import dataclass
import json
import re
from harness_inference_broker import strict_json
from harness_mailbox_input_wire import IDENTIFIER, MAX_FRAME_BYTES
import harness_private_store as store

FIELDS = frozenset(('protocol', 'kind', 'scope_id', 'input_sha256'))
DIGEST = re.compile(r'[0-9a-f]{64}\Z')

@dataclass(frozen=True, slots=True, repr=False)
class MailboxExecutionData:
    scope_id: str
    input_sha256: str
    def __repr__(self):
        return '<MailboxExecutionData labels; no original publication or VM proof>'

def _value(value):
    if (type(value) is not dict or len(value) != len(FIELDS) or set(value) != FIELDS
            or type(value['protocol']) is not int or value['protocol'] != 5
            or value['kind'] != 'guest_mailbox_execute'
            or type(value['scope_id']) is not str or not 1 <= len(value['scope_id']) <= 256
            or IDENTIFIER.fullmatch(value['scope_id']) is None
            or type(value['input_sha256']) is not str or len(value['input_sha256']) != 64
            or DIGEST.fullmatch(value['input_sha256']) is None):
        raise ValueError()
    return MailboxExecutionData(value['scope_id'], value['input_sha256'])

def parse_execution(data):
    """One already bounded payload only; opens/starts nothing, authenticates no sender."""
    try:
        if type(data) is not bytes or not 1 <= len(data) <= MAX_FRAME_BYTES:
            raise ValueError()
        return _value(strict_json(data))
    except (ValueError, TypeError, UnicodeError, OverflowError, RecursionError):
        raise store.Refused('bounded mailbox execution data refused') from None

def execution_frame(value):
    """Labels only, validated before JSON allocation; no writer/current gate or VM."""
    try:
        _value(value)
        payload = json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')
        if not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise ValueError()
    except (ValueError, TypeError, UnicodeError, OverflowError, RecursionError):
        raise store.Refused('bounded mailbox execution data refused') from None
    return len(payload).to_bytes(4, 'big') + payload
