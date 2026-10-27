"""Strict non-success call notice data; no delivery, cleanup or accounting proof."""
from dataclasses import dataclass

from harness_inference_broker import strict_json
import harness_private_store as store
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES

FIELDS = frozenset({'protocol', 'kind', 'scope_id', 'sequence', 'disposition'})


@dataclass(frozen=True, slots=True, repr=False)
class GuestCallNotice:
    scope_id: str
    sequence: int
    disposition: str

    def __repr__(self):
        return '<GuestCallNotice private reply labels>'


def parse_notice(payload):
    """Decode only non-success labels; neither disposition is a budget fact."""
    try:
        if type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded private notice required')
        value = strict_json(payload)
        if (type(value) is not dict or set(value) != FIELDS
                or type(value['protocol']) is not int or value['protocol'] != 2
                or type(value['kind']) is not str or value['kind'] != 'guest_call_notice'
                or type(value['scope_id']) is not str
                or not IDENTIFIER.fullmatch(value['scope_id'])
                or type(value['sequence']) is not int or not 1 <= value['sequence'] <= 2**63-1
                or type(value['disposition']) is not str
                or value['disposition'] not in ('refused', 'unknown')):
            raise store.Refused('fixed non-success notice required')
        return GuestCallNotice(value['scope_id'], value['sequence'], value['disposition'])
    except (store.Refused, ValueError, TypeError):
        raise store.Refused('private guest call notice refused') from None
