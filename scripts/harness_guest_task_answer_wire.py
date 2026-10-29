"""Pure bounded task answer record data; no channel/owner/cleanup authority."""
import json

from harness_guest_task_answer import MAX_ANSWER_BYTES
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES

CHUNK_BYTES = 1500
MAX_RECORDS = (MAX_ANSWER_BYTES+CHUNK_BYTES-1)//CHUNK_BYTES
FIELDS = frozenset({'protocol','kind','scope_id','source_sequence','chunk_sequence',
                    'offset','total_bytes','data_hex'})


def _context(scope, source):
    return (type(scope) is str and IDENTIFIER.fullmatch(scope)
            and type(source) is int and 1 <= source <= 2**63-1)


def validate_answer(data):
    if type(data) is not bytes or len(data) > MAX_ANSWER_BYTES:
        raise store.Refused('bounded UTF-8 task answer data required')
    try:
        data.decode('utf-8')
    except UnicodeError:
        raise store.Refused('bounded UTF-8 task answer data required') from None


def frames(scope, source, data):
    """Encode data only, without publishing or claiming original source context."""
    if not _context(scope,source):
        raise store.Refused('bounded task answer context required')
    validate_answer(data)
    result = []
    for index in range(max(1,(len(data)+CHUNK_BYTES-1)//CHUNK_BYTES)):
        offset = index*CHUNK_BYTES
        payload = json.dumps({'protocol':4,'kind':'guest_task_answer','scope_id':scope,
            'source_sequence':source,'chunk_sequence':index+1,'offset':offset,
            'total_bytes':len(data),'data_hex':data[offset:offset+CHUNK_BYTES].hex()},
            separators=(',',':'),allow_nan=False).encode('ascii')
        if len(payload) > MAX_FRAME_BYTES:
            raise store.Refused('bounded task answer record required')
        result.append(len(payload).to_bytes(4,'big')+payload)
    return result


def parse_chunk(payload, scope, source, sequence, offset, total):
    """Return one expected chunk/total as data; validate UTF-8 after assembly."""
    try:
        if (not _context(scope,source) or type(sequence) is not int or not 1 <= sequence <= MAX_RECORDS
                or type(offset) is not int or offset != (sequence-1)*CHUNK_BYTES
                or total is not None and (type(total) is not int or not 0 <= total <= MAX_ANSWER_BYTES)
                or sequence > 1 and total is None
                or type(payload) is not bytes or not 1 <= len(payload) <= MAX_FRAME_BYTES):
            raise ValueError()
        row = strict_json(payload)
        if (type(row) is not dict or set(row) != FIELDS
                or type(row['protocol']) is not int or row['protocol'] != 4
                or row['kind'] != 'guest_task_answer' or row['scope_id'] != scope
                or type(row['source_sequence']) is not int or row['source_sequence'] != source
                or type(row['chunk_sequence']) is not int or row['chunk_sequence'] != sequence
                or type(row['offset']) is not int or row['offset'] != offset
                or type(row['total_bytes']) is not int or not 0 <= row['total_bytes'] <= MAX_ANSWER_BYTES
                or total is not None and row['total_bytes'] != total):
            raise ValueError()
        remaining = row['total_bytes']-offset
        if remaining < 0 or remaining == 0 and not (row['total_bytes'] == 0 and sequence == 1):
            raise ValueError()
        encoded = row['data_hex']
        if (type(encoded) is not str or len(encoded) != min(CHUNK_BYTES,remaining)*2
                or any(char not in '0123456789abcdef' for char in encoded)):
            raise ValueError()
        return bytes.fromhex(encoded),row['total_bytes']
    except (ValueError,TypeError):
        raise store.Refused('private task answer record refused') from None
