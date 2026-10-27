"""Bounded source-producer preparation data; no IPC origin or dispatch authority."""
from dataclasses import dataclass
import json

from harness_fixture_worker import PrepareOffer, parse_offer as parse_fixture
from harness_guest_call import GuestCallOffer, parse_offer as parse_call
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_worker_control import MAX_FRAME_BYTES

FIELDS = frozenset(('protocol', 'kind', 'fixture', 'call'))


@dataclass(frozen=True, slots=True, repr=False)
class SourceFixtureOffer:
    fixture: PrepareOffer
    call: GuestCallOffer

    def __repr__(self):
        return '<SourceFixtureOffer private preparation labels>'


def parse_offer(payload):
    """Parse one data object only; neither nested frame authenticates its peer."""
    try:
        if type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded source preparation required')
        value = strict_json(payload)
        if (type(value) is not dict or set(value) != FIELDS
                or type(value['protocol']) is not int or value['protocol'] != 2
                or value['kind'] != 'prepare_source_fixture'
                or type(value['fixture']) is not dict or type(value['call']) is not dict):
            raise store.Refused('fixed source preparation fields required')
        fixture = parse_fixture(json.dumps(value['fixture'], separators=(',', ':'),
                                           allow_nan=False).encode('ascii'))
        call = parse_call(json.dumps(value['call'], separators=(',', ':'),
                                    allow_nan=False).encode('ascii'))
        if (fixture.scope_id != call.scope_id or fixture.work != call.work
                or fixture.profile == fixture.work or call.sequence != 1):
            raise store.Refused('original source preparation labels required')
        return SourceFixtureOffer(fixture, call)
    except (ValueError, TypeError, OverflowError, UnicodeError):
        raise store.Refused('private source fixture preparation refused') from None
