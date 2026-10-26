"""Strict protocol2 broker preparation data; no worker, VM or provider start."""
from dataclasses import dataclass
import json

from harness_guest_worker import FIELDS as GUEST_FIELDS, GuestPrepareOffer, parse_offer as parse_guest
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_runtime_profile import relative_path
from harness_worker_control import MAX_FRAME_BYTES

PROVIDER_FIELDS = frozenset({'profile', 'certificate', 'port', 'lifetime_ms', 'maximum'})
MAXIMUM_FIELDS = ('calls', 'input_tokens', 'output_tokens', 'wall_clock_seconds',
                  'request_bytes', 'response_bytes')


@dataclass(frozen=True, slots=True, repr=False)
class GuestCallMaximum:
    calls: int
    input_tokens: int
    output_tokens: int
    wall_clock_seconds: int
    request_bytes: int
    response_bytes: int

    def __repr__(self):
        return '<GuestCallMaximum private finite bounds>'


@dataclass(frozen=True, slots=True, repr=False)
class GuestProviderPolicy:
    profile: str
    certificate: str
    port: int
    lifetime_ms: int
    maximum: GuestCallMaximum

    def __repr__(self):
        return '<GuestProviderPolicy private operator labels>'


@dataclass(frozen=True, slots=True, repr=False)
class GuestBrokerOffer:
    guest: GuestPrepareOffer
    provider: GuestProviderPolicy

    def __repr__(self):
        return '<GuestBrokerOffer private preparation labels>'


def parse_offer(data):
    """Decode exact broker data; labels and maxima confer no original authority.

    Reuse protocol1 guest configuration validation without accepting this new
    version in its preparation-only worker. Actual sources/channels/fresh gates
    remain mandatory before any execution or provider work.
    """
    try:
        if type(data) is not bytes or not 0 < len(data) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded broker preparation required')
        value = strict_json(data)
        if (type(value) is not dict or set(value) != GUEST_FIELDS | {'provider'}
                or type(value['protocol']) is not int or value['protocol'] != 2
                or type(value['kind']) is not str or value['kind'] != 'prepare_guest_broker'):
            raise store.Refused('fixed broker preparation required')
        guest = {name: item for name, item in value.items() if name != 'provider'}
        guest.update(protocol=1, kind='prepare_guest')
        guest = parse_guest(json.dumps(guest, separators=(',', ':'), allow_nan=False).encode('ascii'))
        provider = value['provider']
        if (type(provider) is not dict or set(provider) != PROVIDER_FIELDS
                or any(type(provider[name]) is not str for name in ('profile', 'certificate'))
                or provider['profile'] == provider['certificate']
                or type(provider['port']) is not int or not 1 <= provider['port'] <= 65535
                or type(provider['lifetime_ms']) is not int
                or not 1 <= provider['lifetime_ms'] <= guest.lifetime_ms):
            raise store.Refused('fixed host provider policy required')
        relative_path(provider['profile'])
        relative_path(provider['certificate'])
        maximum = provider['maximum']
        if (type(maximum) is not dict or set(maximum) != set(MAXIMUM_FIELDS)
                or any(type(maximum[name]) is not int or not 1 <= maximum[name] <= 2**63-1
                       for name in MAXIMUM_FIELDS)
                or maximum['calls'] != 1
                or provider['lifetime_ms'] > maximum['wall_clock_seconds'] * 1000):
            raise store.Refused('finite contained one-call maximum required')
        maximum = GuestCallMaximum(*(maximum[name] for name in MAXIMUM_FIELDS))
        provider = GuestProviderPolicy(*(provider[name] for name in
                                          ('profile', 'certificate', 'port', 'lifetime_ms')), maximum)
        return GuestBrokerOffer(guest, provider)
    except (store.Refused, ValueError, TypeError, OverflowError):
        raise store.Refused('private guest broker preparation refused') from None
