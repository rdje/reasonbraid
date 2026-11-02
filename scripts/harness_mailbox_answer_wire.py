"""Complete bounded mailbox answer DATA; no source/completion/usage authority."""
import json

from harness_inference_broker import strict_json
from harness_mailbox_input_wire import CHUNK_BYTES,MAX_FRAME_BYTES,IDENTIFIER
import harness_private_store as store

MAX_ANSWER_BYTES = 65536
MAX_RECORDS = (MAX_ANSWER_BYTES+CHUNK_BYTES-1)//CHUNK_BYTES
MAX_STREAM_BYTES = MAX_RECORDS*(MAX_FRAME_BYTES+4)
REASONS = frozenset({'empty','too_large','contains_nul','invalid_utf8'})
HEADER = frozenset({'protocol','kind','scope_id','source_sequence'})
ANSWER_FIELDS = HEADER | {'chunk_sequence','offset','total_bytes','data_hex'}
NONPUBLISHABLE_FIELDS = HEADER | {'reason'}


def _context(scope,source):
    if (type(scope) is not str or IDENTIFIER.fullmatch(scope) is None
            or type(source) is not int or not 1<=source<=2**63-1):
        raise store.Refused('bounded mailbox answer context required')


def _valid_answer(data):
    if type(data) is not bytes or not 1<=len(data)<=MAX_ANSWER_BYTES or b'\0' in data:
        raise store.Refused('complete valid mailbox answer data required')
    try:
        data.decode('utf-8')
    except UnicodeError:
        raise store.Refused('complete valid mailbox answer data required') from None


def classify_output(data):
    """Classify complete observed DATA only, never missing frames or a producer."""
    if type(data) is not bytes:
        raise store.Refused('complete mailbox output bytes required')
    reason = 'empty' if not data else 'too_large' if len(data)>MAX_ANSWER_BYTES else None
    if reason is None:
        try:
            data.decode('utf-8')
        except UnicodeError:
            reason='invalid_utf8'
        else:
            if b'\0' in data: reason='contains_nul'
    return {'kind':'nonpublishable','reason':reason} if reason else {'kind':'answer','body':data}


def answer_frames(scope,source,outcome):
    """Encode caller DATA. Even a named outcome supplies no original proof."""
    _context(scope,source)
    if type(outcome) is not dict:
        raise store.Refused('closed mailbox answer data required')
    if set(outcome)=={'kind','reason'} and outcome['kind']=='nonpublishable':
        reason=outcome['reason']
        if type(reason) is not str or reason not in REASONS:
            raise store.Refused('named mailbox output reason required')
        values=[{'protocol':5,'kind':'guest_mailbox_nonpublishable','scope_id':scope,
                 'source_sequence':source,'reason':reason}]
    elif set(outcome)=={'kind','body'} and outcome['kind']=='answer':
        data=outcome['body'];_valid_answer(data)
        values=[]
        for index in range((len(data)+CHUNK_BYTES-1)//CHUNK_BYTES):
            offset=index*CHUNK_BYTES
            values.append({'protocol':5,'kind':'guest_mailbox_answer','scope_id':scope,
                'source_sequence':source,'chunk_sequence':index+1,'offset':offset,'total_bytes':len(data),
                'data_hex':data[offset:offset+CHUNK_BYTES].hex()})
    else:
        raise store.Refused('closed mailbox answer data required')
    result=[]
    for value in values:
        payload=json.dumps(value,separators=(',',':'),allow_nan=False).encode('ascii')
        if len(payload)>MAX_FRAME_BYTES: raise store.Refused('bounded mailbox answer record required')
        result.append(len(payload).to_bytes(4,'big')+payload)
    return result


def decode_answer_frames(scope,source,stream):
    """Reconstruct a complete finite result DATA stream, with no actual I/O.

    Actual transport bounds buffers and retains original owner/cut/cancel/join.
    Partial/missing/malformed input is an error, never an empty/known outcome.
    """
    try:
        _context(scope,source)
        if type(stream) is not bytes or not 1<=len(stream)<=MAX_STREAM_BYTES: raise ValueError()
        cursor,total,data=0,None,bytearray()
        for sequence in range(1,MAX_RECORDS+1):
            if len(stream)-cursor<4: raise ValueError()
            length=int.from_bytes(stream[cursor:cursor+4],'big');cursor+=4
            if not 1<=length<=MAX_FRAME_BYTES or len(stream)-cursor<length: raise ValueError()
            row=strict_json(stream[cursor:cursor+length]);cursor+=length
            if (type(row) is not dict or type(row.get('protocol')) is not int or row['protocol']!=5
                    or row.get('scope_id')!=scope or type(row.get('source_sequence')) is not int
                    or row['source_sequence']!=source): raise ValueError()
            if row.get('kind')=='guest_mailbox_nonpublishable':
                if (set(row)!=NONPUBLISHABLE_FIELDS or sequence!=1 or cursor!=len(stream)
                        or type(row['reason']) is not str or row['reason'] not in REASONS): raise ValueError()
                return {'kind':'nonpublishable','reason':row['reason']}
            if (set(row)!=ANSWER_FIELDS or row['kind']!='guest_mailbox_answer'
                    or type(row['chunk_sequence']) is not int or row['chunk_sequence']!=sequence
                    or type(row['offset']) is not int or row['offset']!=(sequence-1)*CHUNK_BYTES
                    or type(row['total_bytes']) is not int or not 1<=row['total_bytes']<=MAX_ANSWER_BYTES
                    or total is not None and total!=row['total_bytes']): raise ValueError()
            total=row['total_bytes'];remaining=total-len(data);text=row['data_hex']
            if (remaining<=0 or row['offset']!=len(data) or type(text) is not str
                    or len(text)!=min(CHUNK_BYTES,remaining)*2
                    or any(char not in '0123456789abcdef' for char in text)): raise ValueError()
            data.extend(bytes.fromhex(text))
            if len(data)==total:
                if cursor!=len(stream): raise ValueError()
                body=bytes(data);_valid_answer(body)
                return {'kind':'answer','body':body}
        raise ValueError()
    except (ValueError,TypeError,UnicodeError,OverflowError):
        raise store.Refused('bounded mailbox answer records refused') from None
