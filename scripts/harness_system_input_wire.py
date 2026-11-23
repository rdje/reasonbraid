"""Closed seven-source system capsule DATA; no source origin or provider grant."""
import fcntl
import json
import os

from harness_inference_broker import strict_json
import harness_private_store as store
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES

ROLES = ('work', 'request', 'profile', 'profile_directory',
         'credential_directory', 'attempts', 'root')
FILE_LIMITS = {1: store.MAX_BYTES, 2: 4096}
FIELDS = frozenset(('protocol', 'kind', 'scope_id', 'sequence', 'pins'))


def parse_capsule(payload):
    """Validate labels/pins only; actual descriptor adoption is separate."""
    try:
        if type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES:
            raise store.Refused('bounded system input capsule required')
        value = strict_json(payload)
        if (type(value) is not dict or set(value) != FIELDS
                or type(value['protocol']) is not int or value['protocol'] != 1
                or value['kind'] != 'system_input_capsule'
                or type(value['scope_id']) is not str
                or not IDENTIFIER.fullmatch(value['scope_id'])
                or type(value['sequence']) is not int or not 1 <= value['sequence'] <= 2**63-1
                or type(value['pins']) is not list or len(value['pins']) != len(ROLES)):
            raise store.Refused('fixed system input capsule fields required')
        pins = []
        for role, row in enumerate(value['pins']):
            if (type(row) is not list or len(row) != (7 if role in FILE_LIMITS else 4)
                    or any(type(item) is not int for item in row)
                    or any(not 0 <= item <= 2**64-1 for item in row[:4])):
                raise store.Refused('bounded system source pins required')
            if role in FILE_LIMITS and (not 0 < row[4] <= FILE_LIMITS[role]
                    or any(not -2**63 <= item <= 2**63-1 for item in row[5:])):
                raise store.Refused('bounded immutable system file pin required')
            pins.append(tuple(row))
        return value['scope_id'], value['sequence'], tuple(pins)
    except (store.Refused, ValueError, TypeError, OverflowError):
        raise store.Refused('private system input capsule refused') from None


def encode_capsule(scope_id, sequence, pins):
    """Encode bounded DATA, never handles, a source-origin proof or permission."""
    try:
        payload = json.dumps({'protocol': 1, 'kind': 'system_input_capsule',
                              'scope_id': scope_id, 'sequence': sequence, 'pins': pins},
                             separators=(',', ':'), allow_nan=False).encode('ascii')
        parse_capsule(payload)
        return len(payload).to_bytes(4, 'big') + payload
    except (ValueError, TypeError, OverflowError):
        raise store.Refused('private system input encoding refused') from None


def source_pin(fd, role, device):
    """Read current kernel metadata for one fixed role; no authority follows."""
    if type(role) is not int or not 0 <= role < len(ROLES):
        raise store.Refused('fixed system source role required')
    metadata = store.validate(fd, device, directory=role not in FILE_LIMITS, private=role != 6)
    if (fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY
            or os.get_inheritable(fd)):
        raise store.Refused('read-only noninheritable system source required')
    pin = (metadata.st_dev, metadata.st_ino, metadata.st_mode, metadata.st_uid)
    if role in FILE_LIMITS:
        if not 0 < metadata.st_size <= FILE_LIMITS[role]:
            raise store.Refused('bounded system source file required')
        pin += (metadata.st_size, metadata.st_mtime_ns, metadata.st_ctime_ns)
    return pin
