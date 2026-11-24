"""Closed system Task preparation DATA; no startup, source or Node authority."""
from dataclasses import dataclass
import json

from harness_guest_broker import GuestCallMaximum, MAXIMUM_FIELDS
from harness_guest_worker import FIELDS as GUEST_FIELDS, GuestPrepareOffer, parse_offer as parse_guest
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_runtime_profile import relative_path
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES

PROVIDER_FIELDS = frozenset(('profile', 'lifetime_ms', 'maximum'))


@dataclass(frozen=True, slots=True, repr=False)
class SystemProviderPolicy:
    profile: str
    lifetime_ms: int
    maximum: GuestCallMaximum

    def __repr__(self):
        return '<SystemProviderPolicy private finite labels>'


@dataclass(frozen=True, slots=True, repr=False)
class SystemBrokerOffer:
    guest: GuestPrepareOffer
    provider: SystemProviderPolicy

    def __repr__(self):
        return '<SystemBrokerOffer private preparation labels>'


def ready_frame(scope_id):
    """Closed system Task readiness DATA; grants no execution or provider use."""
    if type(scope_id) is not str or not IDENTIFIER.fullmatch(scope_id):
        raise store.Refused('bounded system Task readiness scope required')
    payload = json.dumps(dict(protocol=5, kind='guest_system_task_broker_ready',
                              scope_id=scope_id), separators=(',', ':')).encode('ascii')
    return len(payload).to_bytes(4, 'big') + payload


def parse_offer(payload):
    """Validate system protocol5 directly, without fixture policy conversion.

    The top-level port is the fixed guest control port, never a provider route.
    The protected profile separately owns endpoint/model/credential references.
    """
    try:
        if type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded system Task preparation required')
        value = strict_json(payload)
        if (type(value) is not dict or set(value) != GUEST_FIELDS | {'provider'}
                or type(value['protocol']) is not int or value['protocol'] != 5
                or value['kind'] != 'prepare_guest_system_task_broker'):
            raise store.Refused('fixed system Task preparation family required')
        guest = {name: item for name, item in value.items() if name != 'provider'}
        guest.update(protocol=1, kind='prepare_guest')
        guest = parse_guest(json.dumps(guest, separators=(',', ':'), allow_nan=False).encode('ascii'))
        provider = value['provider']
        if (type(provider) is not dict or set(provider) != PROVIDER_FIELDS
                or type(provider['profile']) is not str
                or type(provider['lifetime_ms']) is not int
                or not 1 <= provider['lifetime_ms'] <= guest.lifetime_ms):
            raise store.Refused('fixed system provider policy required')
        relative_path(provider['profile'])
        maximum = provider['maximum']
        if (type(maximum) is not dict or set(maximum) != set(MAXIMUM_FIELDS)
                or any(type(maximum[name]) is not int or not 1 <= maximum[name] <= 2**63-1
                       for name in MAXIMUM_FIELDS)
                or maximum['calls'] != 1
                or provider['lifetime_ms'] > maximum['wall_clock_seconds'] * 1000):
            raise store.Refused('finite contained system call maximum required')
        maximum = GuestCallMaximum(*(maximum[name] for name in MAXIMUM_FIELDS))
        return SystemBrokerOffer(guest, SystemProviderPolicy(
            provider['profile'], provider['lifetime_ms'], maximum))
    except (store.Refused, ValueError, TypeError, OverflowError):
        raise store.Refused('private system Task preparation refused') from None
