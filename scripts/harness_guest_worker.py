"""Strict private guest preparation data; no worker launch or authority.

The trusted caller supplies and retains one anonymous channel and its absolute
preparation cut. Reading a frame neither authenticates its sender nor creates a
session, readiness receipt, inference grant or new execution lifetime.
"""
from dataclasses import dataclass
import math
import time

from harness_fixture_worker import _read
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_runtime_profile import relative_path
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES, MAX_WAIT_SECONDS, prepare_channel

FIELDS = frozenset({'protocol', 'kind', 'scope_id', 'runtime_profile', 'artifacts',
                    'port', 'lifetime_ms'})


@dataclass(frozen=True, slots=True, repr=False)
class GuestPrepareOffer:
    scope_id: str
    runtime_profile: str
    artifacts: str
    port: int
    lifetime_ms: int

    def __repr__(self):
        return '<GuestPrepareOffer private configuration labels>'


def parse_offer(data):
    """Decode only fixed bounded labels matching HostGuestConfig's data rules."""
    try:
        if type(data) is not bytes or not 0 < len(data) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded guest prepare offer required')
        value = strict_json(data)
        if (type(value) is not dict or set(value) != FIELDS
                or type(value['protocol']) is not int or value['protocol'] != 1
                or type(value['kind']) is not str or value['kind'] != 'prepare_guest'
                or type(value['scope_id']) is not str
                or not IDENTIFIER.fullmatch(value['scope_id'])
                or any(type(value[name]) is not str for name in ('runtime_profile', 'artifacts'))
                or type(value['port']) is not int or not 1 <= value['port'] <= 65535
                or type(value['lifetime_ms']) is not int or not 1 <= value['lifetime_ms'] <= 30000):
            raise store.Refused('fixed guest preparation data required')
        relative_path(value['runtime_profile'])
        relative_path(value['artifacts'])
        if value['runtime_profile'] == value['artifacts']:
            raise store.Refused('distinct guest preparation paths required')
        return GuestPrepareOffer(*(value[name] for name in
                                   ('scope_id', 'runtime_profile', 'artifacts', 'port', 'lifetime_ms')))
    except (store.Refused, ValueError, TypeError):
        raise store.Refused('private guest prepare offer refused') from None


def read_offer(channel, *, deadline):
    """Borrow one channel, read one bounded frame, retain the original cut.

    The caller closes the channel on every refusal and gives any subsequent
    bytes to its sole lifecycle reader. This function never owns a process or
    treats the offered lifetime as a renewed admission or spending allowance.
    """
    try:
        if (type(deadline) not in (int, float) or not math.isfinite(deadline)
                or not 0 < deadline - time.monotonic() <= MAX_WAIT_SECONDS):
            raise store.Refused('finite private guest prepare deadline required')
        prepare_channel(channel)
        size = int.from_bytes(_read(channel, 4, deadline), 'big')
        if not 0 < size <= MAX_FRAME_BYTES:
            raise store.Refused('bounded private guest prepare extent required')
        offer = parse_offer(_read(channel, size, deadline))
        if time.monotonic() >= deadline:
            raise store.Refused('private guest prepare deadline')
        return offer
    except (store.Refused, OSError, TypeError, ValueError, OverflowError):
        raise store.Refused('private guest prepare channel refused') from None
