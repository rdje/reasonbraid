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


@dataclass(frozen=True, slots=True, repr=False)
class MailboxSourceData:
    provider_profile: str
    fixture_port: int
    lifetime_ms: int
    call: MailboxCallData

    def __repr__(self):
        return '<MailboxSourceData untrusted preparation labels; no source owner>'


def _value(value):
    if (type(value) is not dict or set(value) != FIELDS
            or type(value['protocol']) is not int or value['protocol'] != 5
            or value['kind'] != 'prepare_mailbox_source'
            or type(value['fixture_port']) is not int or not 1 <= value['fixture_port'] <= 65535
            or type(value['lifetime_ms']) is not int or not 1 <= value['lifetime_ms'] <= 30000):
        raise ValueError()
    profile = relative_path(value['provider_profile'])
    call = parse_call(call_frame(value['call'])[4:])
    if (profile == call.work or profile.startswith(call.work+'/')
            or call.work.startswith(profile+'/')):
        raise ValueError()
    return MailboxSourceData(profile, value['fixture_port'], value['lifetime_ms'], call)


def parse_preparation(payload):
    """Decode one bounded payload; labels authenticate neither peer nor cut."""
    try:
        if type(payload) is not bytes or not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise ValueError()
        return _value(strict_json(payload))
    except (ValueError, TypeError, UnicodeError, OverflowError, RecursionError):
        raise store.Refused('bounded mailbox source preparation refused') from None


def preparation_frame(value):
    """Encode bounded labels only, never an original write, grant or owner."""
    try:
        _value(value)
        payload = json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')
        if not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise ValueError()
        return len(payload).to_bytes(4, 'big') + payload
    except (ValueError, TypeError, UnicodeError, OverflowError, RecursionError):
        raise store.Refused('bounded mailbox source preparation encoding refused') from None
