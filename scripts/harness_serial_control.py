"""Strict protocol3 labels only; original receipt/ordering/authority is separate."""
from dataclasses import dataclass
import json

import harness_guest_call as call_data
import harness_guest_notice as notice_data
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES

EXECUTION_FIELDS = frozenset({'protocol', 'kind', 'scope_id'})
CONSUMED_FIELDS = EXECUTION_FIELDS | {'sequence'}


def _value(payload, kind, fields):
    if type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES:
        raise store.Refused('bounded serial control data required')
    try:
        value = strict_json(payload)
    except ValueError:
        raise store.Refused('strict serial control JSON required') from None
    if (type(value) is not dict or set(value) != fields
            or type(value['protocol']) is not int or value['protocol'] != 3
            or type(value['kind']) is not str or value['kind'] != kind
            or type(value['scope_id']) is not str or not IDENTIFIER.fullmatch(value['scope_id'])
            or 'sequence' in fields and (type(value['sequence']) is not int
                                       or not 1 <= value['sequence'] <= 2**63-1)):
        raise store.Refused('exact serial control family/fields required')
    return value


def _encoded(value):
    return json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')


def parse_execution_grant(payload):
    """Return scope data; only original parent receipt can consume execution."""
    return _value(payload, 'execute_guest', EXECUTION_FIELDS)['scope_id']


@dataclass(frozen=True, slots=True, repr=False)
class SourceConsumed:
    """Copied lifecycle labels, never source Child/cleanup/accounting proof."""
    scope_id: str
    sequence: int

    def __repr__(self):
        return '<SourceConsumed private sequencing labels>'


def parse_source_consumed(payload):
    value = _value(payload, 'source_consumed', CONSUMED_FIELDS)
    return SourceConsumed(value['scope_id'], value['sequence'])


def parse_notice(payload):
    value = _value(payload, 'guest_call_notice', notice_data.FIELDS)
    value['protocol'] = 2  # Internal data-schema reuse; wire2 was already refused.
    return notice_data.parse_notice(_encoded(value))


def parse_offer(payload):
    value = _value(payload, 'guest_call', call_data.FIELDS)
    value['protocol'] = 2
    return call_data.parse_offer(_encoded(value))


def _offer_frame(legacy_frame):
    """Copy validated schema labels into wire3; this establishes no provenance."""
    if (type(legacy_frame) is not bytes or not 4 < len(legacy_frame) <= MAX_FRAME_BYTES+4
            or int.from_bytes(legacy_frame[:4], 'big') != len(legacy_frame)-4):
        raise store.Refused('bounded complete staged-call frame required')
    call_data.parse_offer(legacy_frame[4:])
    value = strict_json(legacy_frame[4:])
    value['protocol'] = 3
    payload = _encoded(value)
    parse_offer(payload)
    return len(payload).to_bytes(4, 'big')+payload
