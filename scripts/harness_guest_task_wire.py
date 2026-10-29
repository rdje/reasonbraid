"""Bounded startup task data; actual original Node/worker gates remain separate."""
import json

from harness_fixture_worker import _read
from harness_guest_task_input import MAX_TASK_BYTES, validate_task
from harness_guest_worker import FIELDS as GUEST_FIELDS
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_runtime_profile import _preparation_guard
from harness_serial_startup import SerialStartup
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES, MAX_WAIT_SECONDS

CHUNK_BYTES = 1500
MAX_RECORDS = (MAX_TASK_BYTES + CHUNK_BYTES - 1) // CHUNK_BYTES
FIELDS = frozenset({'protocol','kind','scope_id','sequence','offset','total_bytes','data_hex'})


def _serial_payload(payload):
    """Normalize fixed task preparation labels only, never its input or origin."""
    try:
        if type(payload) is not bytes or not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded task preparation required')
        value = strict_json(payload)
        if (type(value) is not dict or set(value) != GUEST_FIELDS | {'provider'}
                or type(value['protocol']) is not int or value['protocol'] != 4
                or value['kind'] != 'prepare_guest_task_broker'):
            raise store.Refused('fixed task preparation family required')
        value.update(protocol=3,kind='prepare_guest_serial_broker')
        return json.dumps(value,separators=(',',':'),allow_nan=False).encode('ascii')
    except (store.Refused,ValueError,TypeError,OverflowError):
        raise store.Refused('private task preparation refused') from None


def parse_offer(payload):
    from harness_serial_broker import parse_offer as parse_serial
    return parse_serial(_serial_payload(payload))


def ready_frame(scope_id):
    if type(scope_id) is not str or not IDENTIFIER.fullmatch(scope_id):
        raise store.Refused('bounded task readiness scope required')
    payload = json.dumps({'protocol':4,'kind':'guest_task_broker_ready','scope_id':scope_id},
                         separators=(',',':')).encode('ascii')
    return len(payload).to_bytes(4,'big')+payload


def _chunk(payload, scope, sequence, offset, total):
    """Strict data validation, without a channel read or origin/admission claim."""
    try:
        if type(payload) is not bytes or not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded task record bytes required')
        row = strict_json(payload)
        if (type(row) is not dict or set(row) != FIELDS
                or type(row['protocol']) is not int or row['protocol'] != 4
                or row['kind'] != 'guest_task_input' or row['scope_id'] != scope
                or type(row['sequence']) is not int or row['sequence'] != sequence
                or type(row['offset']) is not int or row['offset'] != offset
                or type(row['total_bytes']) is not int or not 1 <= row['total_bytes'] <= MAX_TASK_BYTES
                or total is not None and row['total_bytes'] != total):
            raise store.Refused('ordered bounded task record required')
        total = row['total_bytes']
        encoded = row['data_hex']
        if (type(encoded) is not str or not 2 <= len(encoded) <= CHUNK_BYTES * 2
                or len(encoded) % 2 or any(char not in '0123456789abcdef' for char in encoded)):
            raise store.Refused('fixed lower-hex task chunk required')
        data = bytes.fromhex(encoded)
        if len(data) != min(CHUNK_BYTES,total-offset):
            raise store.Refused('exact task chunk extent required')
        return data,total
    except (store.Refused,ValueError,TypeError):
        raise store.Refused('private task startup record refused') from None


def receive_task_input(startup, scope_id, *, deadline, cancel):
    """Claim once before reading; retain startup/control/slots on any refusal.

    This starts no parent reader, file, child, VM or provider and sends nothing.
    Native read cleanup exceptions propagate with their actual owners. Cancel
    checks surround each existing bounded read; a blocked read can await its
    original startup cut. The outer fixed caller retains and finishes startup.
    """
    if type(startup) is not SerialStartup:
        raise store.Refused('actual original serial startup required')
    channel = startup._claim_task_input()
    if (deadline is None or not callable(cancel) or type(scope_id) is not str
            or not IDENTIFIER.fullmatch(scope_id)):
        raise store.Refused('original task scope/cut/cancel required')
    _preparation_guard(deadline,cancel)
    cut = min(deadline,startup.startup_started+MAX_WAIT_SECONDS)

    def guard():
        startup.check()
        _preparation_guard(cut,cancel)

    data,total = bytearray(),None
    for sequence in range(1,MAX_RECORDS+1):
        guard()
        length = int.from_bytes(_read(channel,4,cut),'big')
        guard()
        if not 1 <= length <= MAX_FRAME_BYTES:
            raise store.Refused('bounded task startup frame required')
        payload = _read(channel,length,cut)
        guard()
        chunk,total = _chunk(payload,scope_id,sequence,len(data),total)
        data.extend(chunk)
        if len(data) == total:
            original = bytes(data)
            validate_task(original)
            guard()
            startup._complete_task_input(scope_id,original)
            return original
    raise store.Refused('bounded task startup record count exceeded')
