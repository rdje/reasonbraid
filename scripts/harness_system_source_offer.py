"""Closed CA-less system source preparation DATA; no launcher or Node origin."""
from dataclasses import dataclass
import json

from harness_guest_call import GuestCallOffer, parse_offer as parse_call
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_runtime_profile import relative_path
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES

PREPARE_FIELDS = frozenset(('protocol', 'kind', 'scope_id', 'call_id', 'profile', 'work', 'lifetime_ms'))
FIELDS = frozenset(('protocol', 'kind', 'system', 'call'))


@dataclass(frozen=True, slots=True, repr=False)
class SystemPrepareOffer:
    scope_id: str
    call_id: str
    profile: str
    work: str
    lifetime_ms: int

    def __repr__(self):
        return '<SystemPrepareOffer private finite labels>'


@dataclass(frozen=True, slots=True, repr=False)
class SystemSourceOffer:
    system: SystemPrepareOffer
    call: GuestCallOffer

    def __repr__(self):
        return '<SystemSourceOffer private source labels>'


def parse_offer(payload):
    try:
        if type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded system source preparation required')
        row = strict_json(payload)
        if (type(row) is not dict or set(row) != FIELDS
                or type(row['protocol']) is not int or row['protocol'] != 1
                or row['kind'] != 'prepare_system_source'
                or type(row['system']) is not dict or type(row['call']) is not dict):
            raise store.Refused('fixed system source family required')
        value = row['system']
        if (set(value) != PREPARE_FIELDS or type(value['protocol']) is not int or value['protocol'] != 1
                or value['kind'] != 'prepare_system'
                or any(type(value[name]) is not str or not IDENTIFIER.fullmatch(value[name])
                       for name in ('scope_id', 'call_id'))
                or any(type(value[name]) is not str for name in ('profile', 'work'))
                or type(value['lifetime_ms']) is not int or not 1 <= value['lifetime_ms'] <= 30000):
            raise store.Refused('fixed finite system preparation required')
        relative_path(value['profile'])
        relative_path(value['work'])
        system = SystemPrepareOffer(*(value[name] for name in
            ('scope_id', 'call_id', 'profile', 'work', 'lifetime_ms')))
        call = parse_call(json.dumps(row['call'], separators=(',', ':'), allow_nan=False).encode('ascii'))
        if system.scope_id != call.scope_id or system.work != call.work or system.profile == system.work:
            raise store.Refused('exact original system source labels required')
        return SystemSourceOffer(system, call)
    except (store.Refused, ValueError, TypeError, OverflowError):
        raise store.Refused('private system source preparation refused') from None
