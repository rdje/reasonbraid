"""Closed mailbox source preparation DATA; no source, key, Node or use grant."""
from dataclasses import dataclass
import json

from harness_inference_broker import strict_json
from harness_mailbox_call_wire import MailboxCallData, call_frame, parse_call
from harness_mailbox_input_wire import MAX_FRAME_BYTES
import harness_private_store as store
from harness_runtime_profile import relative_path

FIELDS = frozenset(('protocol', 'kind', 'provider_profile', 'fixture_port',
                    'lifetime_ms', 'call'))
SYSTEM_FIELDS = FIELDS - {'fixture_port'}
FIXTURE_KIND = 'prepare_mailbox_source'
SYSTEM_KIND = 'prepare_mailbox_source_system'


@dataclass(frozen=True, slots=True, repr=False)
class MailboxSourceData:
    provider_profile: str
    fixture_port: int
    lifetime_ms: int
    call: MailboxCallData

    def __repr__(self):
        return '<MailboxSourceData untrusted preparation labels; no source owner>'


@dataclass(frozen=True, slots=True, repr=False)
class MailboxSystemSourceData:
    provider_profile: str
    lifetime_ms: int
    call: MailboxCallData

    def __repr__(self):
        return '<MailboxSystemSourceData untrusted preparation labels; no source owner>'


def _labels(value, fields, kind):
    if (type(value) is not dict or set(value) != fields
            or type(value['protocol']) is not int or value['protocol'] != 5
            or value['kind'] != kind
            or type(value['lifetime_ms']) is not int or not 1 <= value['lifetime_ms'] <= 30000):
        raise ValueError()
    profile = relative_path(value['provider_profile'])
    call = parse_call(call_frame(value['call'])[4:])
    if (profile == call.work or profile.startswith(call.work+'/')
            or call.work.startswith(profile+'/')):
        raise ValueError()
    return profile, value['lifetime_ms'], call


def _value(value):
    profile, lifetime, call = _labels(value, FIELDS, FIXTURE_KIND)
    port = value['fixture_port']
    if type(port) is not int or not 1 <= port <= 65535:
        raise ValueError()
    return MailboxSourceData(profile, port, lifetime, call)


def _system_value(value):
    return MailboxSystemSourceData(*_labels(
        value, SYSTEM_FIELDS, SYSTEM_KIND))


def _selected_value(value):
    if type(value) is not dict:
        raise ValueError()
    kind = value.get('kind')
    if kind == FIXTURE_KIND:
        return _value(value)
    if kind == SYSTEM_KIND:
        return _system_value(value)
    raise ValueError()


def _parse(payload, decode):
    try:
        if type(payload) is not bytes or not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise ValueError()
        return decode(strict_json(payload))
    except (ValueError, TypeError, UnicodeError, OverflowError, RecursionError):
        raise store.Refused('bounded mailbox source preparation refused') from None


def parse_preparation(payload):
    """Decode the existing fixture preparation labels."""
    return _parse(payload, _value)


def parse_system_preparation(payload):
    """Decode bounded system preparation labels."""
    return _parse(payload, _system_value)


def parse_selected_preparation(payload):
    """Decode the one closed preparation family selected on the original pipe."""
    return _parse(payload, _selected_value)


def _frame(value, decode):
    try:
        decode(value)
        payload = json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')
        if not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise ValueError()
        return len(payload).to_bytes(4, 'big') + payload
    except (ValueError, TypeError, UnicodeError, OverflowError, RecursionError):
        raise store.Refused('bounded mailbox source preparation encoding refused') from None


def preparation_frame(value):
    """Encode fixture preparation labels."""
    return _frame(value, _value)


def system_preparation_frame(value):
    """Encode system preparation labels."""
    return _frame(value, _system_value)
