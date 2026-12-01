"""Finite protocol5 startup DATA; no source, channel, host or launch authority."""
from dataclasses import dataclass
import json

from harness_inference_broker import strict_json
from harness_mailbox_input_wire import IDENTIFIER, MAX_FRAME_BYTES
import harness_private_store as store
from harness_runtime_profile import relative_path

FIELDS = frozenset({'protocol', 'kind', 'profile', 'scope_id', 'runtime_profile',
                    'artifacts', 'provider_profile', 'certificate', 'host_control_port',
                    'fixture_port', 'startup_lifetime_ms', 'call_lifetime_ms'})
PROFILE = 'darwin_arm64_serial_mailbox'
PATHS = ('runtime_profile', 'artifacts', 'provider_profile', 'certificate')
FIXTURE_KIND = 'prepare_mailbox'
SYSTEM_KIND = 'prepare_mailbox_system'
SYSTEM_FIELDS = FIELDS - {'certificate', 'fixture_port'}


@dataclass(frozen=True, slots=True, repr=False)
class MailboxStartupData:
    scope_id: str
    runtime_profile: str
    artifacts: str
    provider_profile: str
    certificate: str
    host_control_port: int
    fixture_port: int
    startup_lifetime_ms: int
    call_lifetime_ms: int

    def __repr__(self):
        return '<MailboxStartupData untrusted labels; no startup owner>'


@dataclass(frozen=True, slots=True, repr=False)
class MailboxSystemStartupData:
    scope_id: str
    runtime_profile: str
    artifacts: str
    provider_profile: str
    host_control_port: int
    startup_lifetime_ms: int
    call_lifetime_ms: int

    def __repr__(self):
        return '<MailboxSystemStartupData untrusted labels; no startup owner>'


def _parse(data, kinds):
    try:
        if type(data) is not bytes or not 1 <= len(data) <= MAX_FRAME_BYTES:
            raise ValueError()
        value = strict_json(data)
        if type(value) is not dict or value.get('kind') not in kinds:
            raise ValueError()
        system = value['kind'] == SYSTEM_KIND
        fields = SYSTEM_FIELDS if system else FIELDS
        paths = PATHS[:-1] if system else PATHS
        ports = ('host_control_port',) if system else ('host_control_port', 'fixture_port')
        if (set(value) != fields
                or type(value['protocol']) is not int or value['protocol'] != 5
                or value['profile'] != PROFILE
                or type(value['scope_id']) is not str
                or IDENTIFIER.fullmatch(value['scope_id']) is None):
            raise ValueError()
        for index, field in enumerate(paths):
            path = relative_path(value[field])
            if any(path == value[other] or path.startswith(value[other] + '/')
                   or value[other].startswith(path + '/') for other in paths[:index]):
                raise ValueError()
        for field in ports:
            if type(value[field]) is not int or not 1 <= value[field] <= 65535:
                raise ValueError()
        if not system and value['host_control_port'] == value['fixture_port']:
            raise ValueError()
        startup, call = value['startup_lifetime_ms'], value['call_lifetime_ms']
        if type(startup) is not int or not 1 <= startup <= 30000 or type(call) is not int or not 1 <= call <= startup:
            raise ValueError()
        family = MailboxSystemStartupData if system else MailboxStartupData
        return family(*(value[field] for field in
            ('scope_id', *paths, *ports, 'startup_lifetime_ms', 'call_lifetime_ms')))
    except (ValueError, TypeError, UnicodeError, OverflowError):
        raise store.Refused('bounded mailbox startup data refused') from None


def parse_preparation(data):
    """Decode fixture labels only, without the four-byte length prefix."""
    return _parse(data, (FIXTURE_KIND,))


def parse_selected_preparation(data):
    """Decode exact fixture or system labels for the original startup pipe."""
    return _parse(data, (FIXTURE_KIND, SYSTEM_KIND))


def readiness_frame(scope):
    """Encode labels only. This is neither a send nor readiness/source proof."""
    if type(scope) is not str or IDENTIFIER.fullmatch(scope) is None:
        raise store.Refused('bounded mailbox readiness scope required')
    payload = json.dumps({'protocol': 5, 'kind': 'guest_mailbox_ready',
                          'scope_id': scope}, separators=(',', ':'), allow_nan=False).encode('ascii')
    if not 1 <= len(payload) <= MAX_FRAME_BYTES:
        raise store.Refused('bounded mailbox readiness data refused')
    return len(payload).to_bytes(4, 'big') + payload
