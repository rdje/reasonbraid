"""Unselected strict protocol3 data; no startup, ordering or spending authority."""
import json

from harness_guest_broker import parse_offer as parse_one_call
from harness_guest_worker import FIELDS as GUEST_FIELDS
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES


def parse_offer(payload):
    """Validate the separate family, then reuse fixed one-call policy rules.

    Pool capacity comes from actual startup ownership, never this preparation.
    Returned immutable labels grant no source, sequence, VM or provider work.
    """
    try:
        if type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded serial preparation required')
        value = strict_json(payload)
        if (type(value) is not dict or set(value) != GUEST_FIELDS | {'provider'}
                or type(value['protocol']) is not int or value['protocol'] != 3
                or type(value['kind']) is not str or value['kind'] != 'prepare_guest_serial_broker'):
            raise store.Refused('fixed serial preparation family required')
        value.update(protocol=2, kind='prepare_guest_broker')
        return parse_one_call(json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii'))
    except (store.Refused, ValueError, TypeError, OverflowError):
        raise store.Refused('private serial preparation refused') from None


def ready_frame(scope_id):
    """Encode scope data only; actual original preparation/receipt is separate."""
    if type(scope_id) is not str or not IDENTIFIER.fullmatch(scope_id):
        raise store.Refused('bounded serial readiness scope required')
    payload = json.dumps({'protocol': 3, 'kind': 'guest_serial_broker_ready',
                          'scope_id': scope_id}, separators=(',', ':'), allow_nan=False).encode('ascii')
    if not 0 < len(payload) <= MAX_FRAME_BYTES:
        raise store.Refused('bounded serial readiness required')
    return len(payload).to_bytes(4, 'big')+payload
