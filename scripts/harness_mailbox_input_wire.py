"""Pure finite mailbox input records; no channel/origin/startup/launch authority."""
import json
import re

from harness_inference_broker import strict_json
from harness_mailbox_input import MAX_MAILBOX_BYTES, validate_mailbox, _instant
import harness_private_store as store

CHUNK_BYTES = 1500
MAX_FRAME_BYTES = 4096
MAX_RECORDS = (MAX_MAILBOX_BYTES+CHUNK_BYTES-1)//CHUNK_BYTES
MAX_STREAM_BYTES = MAX_RECORDS*(MAX_FRAME_BYTES+4)
IDENTIFIER = re.compile(r'[A-Za-z0-9_-]{1,256}\Z')
FIELDS = frozenset({'protocol','kind','scope_id','sequence','offset','total_bytes','data_hex'})


def _scope(scope):
    if type(scope) is not str or IDENTIFIER.fullmatch(scope) is None:
        raise store.Refused('bounded mailbox input record scope required')


def _validate_record_input(data):
    validate_mailbox(data)
    value = strict_json(data)
    command = value['command']
    # Canonical producer includes optional reply_to as explicit null. Preserve
    # accepted JSON bytes; do not fill defaults or normalize metadata silently.
    if 'reply_to' not in command['input']:
        raise store.Refused('canonical mailbox input record values required')
    for fields,names in ((command['input'],('created_at','expires_at')),
                         (command['root']['limits'],('issued_at','expires_at')),
                         (command['reservation'],('issued_at','expires_at'))):
        for name in names:
            year,month,day,hour,minute,second,nanos = _instant(fields[name])
            year_text = f'{year:04d}' if 0<=year<=9999 else f'{year:+05d}'
            fraction = ('' if nanos==0 else f'.{nanos//1000000:03d}' if nanos%1000000==0
                        else f'.{nanos//1000:06d}' if nanos%1000==0 else f'.{nanos:09d}')
            canonical = f'{year_text}-{month:02d}-{day:02d}T{hour:02d}:{minute:02d}:{second:02d}{fraction}Z'
            if fields[name]!=canonical:
                raise store.Refused('canonical mailbox input record values required')


def input_frames(scope,data):
    """Encode complete DATA only; a matching label grants no actual scope."""
    _scope(scope)
    _validate_record_input(data)
    result = []
    for index in range((len(data)+CHUNK_BYTES-1)//CHUNK_BYTES):
        offset = index*CHUNK_BYTES
        payload = json.dumps({'protocol':5,'kind':'guest_mailbox_input','scope_id':scope,
            'sequence':index+1,'offset':offset,'total_bytes':len(data),
            'data_hex':data[offset:offset+CHUNK_BYTES].hex()},separators=(',',':'),allow_nan=False).encode('ascii')
        if len(payload)>MAX_FRAME_BYTES:
            raise store.Refused('bounded mailbox input record required')
        result.append(len(payload).to_bytes(4,'big')+payload)
    return result


def decode_input_frames(scope,stream):
    """Reconstruct exact complete bytes from an already bounded finite stream.

    This does no file/socket read or startup claim. Actual transport must bound
    its own buffer/framing before receiving and retain original cut/cancel/owner.
    """
    try:
        _scope(scope)
        if type(stream) is not bytes or not 1<=len(stream)<=MAX_STREAM_BYTES:
            raise ValueError()
        cursor,total,data = 0,None,bytearray()
        for sequence in range(1,MAX_RECORDS+1):
            if len(stream)-cursor<4: raise ValueError()
            length = int.from_bytes(stream[cursor:cursor+4],'big');cursor+=4
            if not 1<=length<=MAX_FRAME_BYTES or len(stream)-cursor<length: raise ValueError()
            row = strict_json(stream[cursor:cursor+length]);cursor+=length
            if (type(row) is not dict or set(row)!=FIELDS or type(row['protocol']) is not int
                    or row['protocol']!=5 or row['kind']!='guest_mailbox_input' or row['scope_id']!=scope
                    or type(row['sequence']) is not int or row['sequence']!=sequence
                    or type(row['offset']) is not int or row['offset']!=(sequence-1)*CHUNK_BYTES
                    or type(row['total_bytes']) is not int or not 1<=row['total_bytes']<=MAX_MAILBOX_BYTES
                    or total is not None and total!=row['total_bytes']):
                raise ValueError()
            total = row['total_bytes'];remaining=total-len(data)
            if remaining<=0 or row['offset']!=len(data): raise ValueError()
            text = row['data_hex']
            if (type(text) is not str or len(text)!=min(CHUNK_BYTES,remaining)*2
                    or any(char not in '0123456789abcdef' for char in text)):
                raise ValueError()
            data.extend(bytes.fromhex(text))
            if len(data)==total:
                if cursor!=len(stream): raise ValueError()
                result=bytes(data)
                _validate_record_input(result)
                return result
        raise ValueError()
    except (ValueError,TypeError,UnicodeError,OverflowError):
        raise store.Refused('bounded mailbox input records refused') from None
