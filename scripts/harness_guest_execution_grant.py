"""Strict execution-grant labels; parsing alone supplies no original authority."""
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES

FIELDS = frozenset({'protocol', 'kind', 'scope_id'})


def parse_execution_grant(payload):
    """Return scope data only; the original parent owns receipt and consumption.

    No port, command, deadline, allowance, usage or outer outcome is accepted.
    """
    try:
        if type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded private execution grant required')
        value = strict_json(payload)
        if (type(value) is not dict or set(value) != FIELDS
                or type(value['protocol']) is not int or value['protocol'] != 2
                or type(value['kind']) is not str or value['kind'] != 'execute_guest'
                or type(value['scope_id']) is not str
                or not IDENTIFIER.fullmatch(value['scope_id'])):
            raise store.Refused('fixed execution grant required')
        return value['scope_id']
    except (store.Refused, ValueError, TypeError):
        raise store.Refused('private guest execution grant refused') from None
