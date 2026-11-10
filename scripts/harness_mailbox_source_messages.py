"""Closed protocol5 source message DATA; never a receive, owner or use grant."""
from dataclasses import dataclass
import json

from harness_inference_broker import strict_json
from harness_mailbox_call_wire import MailboxCallData, call_frame, parse_call, DIGEST
from harness_mailbox_input_wire import MAX_FRAME_BYTES
from harness_mailbox_provider import MAX_RESPONSE_BYTES
from harness_provider_receipt import MAX_COUNT
import harness_private_store as store

READY = 'mailbox_source_ready'
DISPATCH = 'mailbox_source_dispatch'
RESPONSE = 'mailbox_source_response'
COMPLETED = 'mailbox_source_completed'
BASE_FIELDS = frozenset(('protocol', 'kind', 'call', 'response_bytes'))
RESPONSE_FIELDS = BASE_FIELDS | {'response_sha256'}
COMPLETED_FIELDS = RESPONSE_FIELDS | {'calls', 'input_tokens', 'output_tokens'}


class _Labels:
    __slots__ = ()

    def __repr__(self):
        return '<'+type(self).__name__+' untrusted labels; no source or grant>'


@dataclass(frozen=True, slots=True, repr=False)
class MailboxSourceReadyData(_Labels):
    call: MailboxCallData
    response_bytes: int


@dataclass(frozen=True, slots=True, repr=False)
class MailboxSourceDispatchData(_Labels):
    call: MailboxCallData
    response_bytes: int


@dataclass(frozen=True, slots=True, repr=False)
class MailboxSourceResponseData(_Labels):
    call: MailboxCallData
    response_bytes: int
    response_sha256: str


@dataclass(frozen=True, slots=True, repr=False)
class MailboxSourceCompletedData(_Labels):
    call: MailboxCallData
    response_bytes: int
    response_sha256: str
    calls: int
    input_tokens: int | None
    output_tokens: int | None


def _value(value, kind):
    fields = (BASE_FIELDS if kind in (READY,DISPATCH) else
              RESPONSE_FIELDS if kind == RESPONSE else COMPLETED_FIELDS)
    if (kind not in (READY,DISPATCH,RESPONSE,COMPLETED) or type(value) is not dict
            or len(value) != len(fields) or set(value) != fields
            or type(value['protocol']) is not int or value['protocol'] != 5
            or type(value['kind']) is not str or value['kind'] != kind
            or type(value['response_bytes']) is not int
            or not 1 <= value['response_bytes'] <= MAX_RESPONSE_BYTES
            or kind in (READY,DISPATCH) and value['response_bytes'] != MAX_RESPONSE_BYTES):
        raise ValueError()
    if kind in (RESPONSE,COMPLETED):
        digest = value['response_sha256']
        if type(digest) is not str or DIGEST.fullmatch(digest) is None:
            raise ValueError()
    if kind == COMPLETED:
        if type(value['calls']) is not int or value['calls'] != 1:
            raise ValueError()
        for field in ('input_tokens','output_tokens'):
            count = value[field]
            if count is not None and (type(count) is not int or not 0 <= count <= MAX_COUNT):
                raise ValueError()
    # Validate all outer scalars before any nested JSON allocation. The existing
    # Call codec enforces the same full labels/limits and accepts no source owner.
    call = parse_call(call_frame(value['call'])[4:])
    if kind == READY:
        return MailboxSourceReadyData(call, value['response_bytes'])
    if kind == DISPATCH:
        return MailboxSourceDispatchData(call, value['response_bytes'])
    if kind == RESPONSE:
        return MailboxSourceResponseData(call, value['response_bytes'], value['response_sha256'])
    return MailboxSourceCompletedData(call, value['response_bytes'], value['response_sha256'],
        value['calls'], value['input_tokens'], value['output_tokens'])


def _parse(payload, kind):
    try:
        if type(payload) is not bytes or not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise ValueError()
        return _value(strict_json(payload), kind)
    except (ValueError,TypeError,UnicodeError,OverflowError,RecursionError):
        raise store.Refused('bounded mailbox source message refused') from None


def _frame(value, kind):
    try:
        _value(value, kind)
        payload = json.dumps(value, separators=(',', ':'), allow_nan=False).encode('ascii')
        if not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise ValueError()
        return len(payload).to_bytes(4, 'big')+payload
    except (ValueError,TypeError,UnicodeError,OverflowError,RecursionError):
        raise store.Refused('bounded mailbox source message encoding refused') from None


def ready_frame(value):
    return _frame(value, READY)


def parse_ready(payload):
    return _parse(payload, READY)


def dispatch_frame(value):
    return _frame(value, DISPATCH)


def parse_dispatch(payload):
    return _parse(payload, DISPATCH)


def response_frame(value):
    """Metadata prefix/payload only; caller must separately own any body send."""
    return _frame(value, RESPONSE)


def parse_response(payload):
    return _parse(payload, RESPONSE)


def completed_frame(value):
    return _frame(value, COMPLETED)


def parse_completed(payload):
    return _parse(payload, COMPLETED)
