"""Private bounded raw-read data codec; no channel, child or Node authority."""
from dataclasses import dataclass
import json
import re

import harness_private_store as store
from harness_worker_control import MAX_FRAME_BYTES

REQUEST = b'RB-RAW-READ-1\n'
RESULT = b'RB-RAW-RESULT-1\n'
MAX_READ = MAX_FRAME_BYTES+5
FD_CAP = 128
MAX_ERRORS = 2*FD_CAP+64
MAX_ERROR_RECORD = 256
MAX_DIAGNOSTIC = 2+MAX_ERRORS*(MAX_ERROR_RECORD+1)
REQUEST_BYTES = len(REQUEST)+8
RESULT_HEADER = len(RESULT)+5
DATA, EOF, REFUSED, ERROR, INCOMPLETE = range(5)
NAME = re.compile(r'[A-Za-z_][A-Za-z_0-9.]{0,63}')


def bounds(minimum, maximum):
    if (type(minimum) is not int or type(maximum) is not int
            or not 1 <= minimum <= maximum <= MAX_READ):
        raise store.Refused('bounded raw read extents required')


def request_frame(minimum, maximum):
    bounds(minimum, maximum)
    return REQUEST+minimum.to_bytes(4, 'big')+maximum.to_bytes(4, 'big')


def parse_request(data):
    if type(data) is not bytes or len(data) != REQUEST_BYTES or not data.startswith(REQUEST):
        raise store.Refused('fixed raw read request required')
    minimum, maximum = (int.from_bytes(data[offset:offset+4], 'big')
                        for offset in (len(REQUEST), len(REQUEST)+4))
    bounds(minimum, maximum)
    return minimum, maximum


def _record(value):
    if (type(value) is not dict or set(value) != {'type', 'errno', 'message'}
            or type(value['type']) is not str or not NAME.fullmatch(value['type'])
            or (value['errno'] is not None and (type(value['errno']) is not int
                or not -(2**31) <= value['errno'] < 2**31))
            or type(value['message']) is not str
            or len(value['message'].encode('utf-8')) > 128
            or len(json.dumps(value, separators=(',', ':')).encode('ascii')) > MAX_ERROR_RECORD):
        raise store.Refused('bounded raw read failure record required')


def error_payload(error):
    """Retain ordered distinct actual causes; never truncate into completeness.

    The helper's FD cap bounds mark/drain failures. Context/cause/group records
    retain their actual type/errno/message; cycles and shared exceptions appear
    once. Unsupported size/type raises instead of dropping an observed cause.
    """
    seen, records = set(), []
    def visit(current):
        if id(current) in seen:
            return
        seen.add(id(current))
        if len(seen) > MAX_ERRORS:
            raise store.Refused('raw read failure count exceeds bound')
        prior = current.__cause__ if current.__cause__ is not None else current.__context__
        if prior is not None:
            visit(prior)
        if isinstance(current, BaseExceptionGroup):
            for child in current.exceptions:
                visit(child)
        value = {'type': type(current).__module__+'.'+type(current).__qualname__,
                 'errno': getattr(current, 'errno', None), 'message': str(current)}
        _record(value)
        records.append(value)
    visit(error)
    data = json.dumps(records, separators=(',', ':')).encode('ascii')
    if not 0 < len(data) <= MAX_DIAGNOSTIC:
        raise store.Refused('raw read failure encoding exceeds bound')
    return data


def _pairs(items):
    result = {}
    for key, value in items:
        if key in result:
            raise store.Refused('duplicate raw read failure field')
        result[key] = value
    return result


def parse_errors(payload):
    try:
        if type(payload) is not bytes or not 0 < len(payload) <= MAX_DIAGNOSTIC:
            raise store.Refused('bounded raw read failure payload required')
        records = json.loads(payload, object_pairs_hook=_pairs)
        if type(records) is not list or not 1 <= len(records) <= MAX_ERRORS:
            raise store.Refused('bounded raw read failure list required')
        for value in records:
            _record(value)
        return tuple((value['type'], value['errno'], value['message']) for value in records)
    except (ValueError, TypeError, UnicodeError, RecursionError):
        raise store.Refused('raw read failure payload refused') from None


def result_frame(status, payload):
    if type(status) is not int or status not in (DATA, EOF, REFUSED, ERROR, INCOMPLETE):
        raise store.Refused('fixed raw read result status required')
    maximum = MAX_READ if status in (DATA, EOF) else MAX_DIAGNOSTIC
    if type(payload) is not bytes or len(payload) > maximum:
        raise store.Refused('bounded raw read result required')
    if status in (REFUSED, ERROR):
        parse_errors(payload)
    if status == INCOMPLETE and payload:
        raise store.Refused('incomplete failure has no complete payload')
    return RESULT+bytes([status])+len(payload).to_bytes(4, 'big')+payload


@dataclass(frozen=True, slots=True, repr=False)
class RawReadResult:
    status: int
    data: bytes
    errors: tuple

    def __repr__(self):
        return '<RawReadResult private untrusted data>'


def parse_result(data, minimum, maximum):
    bounds(minimum, maximum)
    if (type(data) is not bytes or len(data) < RESULT_HEADER
            or not data.startswith(RESULT)):
        raise store.Refused('fixed raw read result required')
    status = data[len(RESULT)]
    length = int.from_bytes(data[len(RESULT)+1:RESULT_HEADER], 'big')
    payload = data[RESULT_HEADER:]
    if length != len(payload):
        raise store.Refused('exact raw read result extent required')
    result_frame(status, payload)  # Same bounded schema, no child/cleanup proof.
    if status == DATA and not minimum <= length <= maximum:
        raise store.Refused('raw data outside requested extents')
    if status == EOF and not 0 <= length < minimum:
        raise store.Refused('raw EOF outside requested extents')
    return RawReadResult(status, payload if status in (DATA, EOF) else b'',
                         parse_errors(payload) if status in (REFUSED, ERROR) else ())
