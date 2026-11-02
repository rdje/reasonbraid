"""Closed full mailbox DATA and private file custody; no runtime/Node authority."""
from pathlib import Path
import re
import uuid

from harness_inference_broker import strict_json
from harness_mailbox_firmware_wire import MAX_MAILBOX_BYTES, FIRMWARE_NAME
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from harness_runtime_profile import _preparation_guard

MAILBOX_NAME = 'mailbox-input.json'
RESOURCES = frozenset({'calls','input_tokens','output_tokens','wall_clock_seconds'})
INSTANT = re.compile(r'([0-9]{4}|-[0-9]{4,6}|\+[0-9]{5,6})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})(?:\.([0-9]{1,9}))?Z\Z')


def _fields(value, required, optional=frozenset()):
    if type(value) is not dict or not required <= value.keys() or not value.keys() <= required | optional:
        raise ValueError()


def _integer(value, maximum, minimum=0):
    if type(value) is not int or not minimum <= value <= maximum:
        raise ValueError()
    return value


def _text(value, maximum):
    if type(value) is not str or '\0' in value or not 1 <= len(value.encode('utf-8')) <= maximum:
        raise ValueError()


def _id(value, prefix):
    if type(value) is not str or not value.startswith(prefix):
        raise ValueError()
    tail = value[len(prefix):]
    if str(uuid.UUID(tail)) != tail:
        raise ValueError()


def _instant(value):
    # Canonical UTC producer values, including Chrono's signed extended years.
    # Integer/calendar tuples avoid Python datetime's narrower year range and
    # preserve nanoseconds/leap-second ordering without sampling a live clock.
    if type(value) is not str or len(value) > 33:
        raise ValueError()
    match = INSTANT.fullmatch(value)
    if match is None:
        raise ValueError()
    year,month,day,hour,minute,second = map(int,match.groups()[:6])
    if not -262143 <= year <= 262142 or not 1 <= month <= 12:
        raise ValueError()
    leap = year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)
    days = (31,29 if leap else 28,31,30,31,30,31,31,30,31,30,31)
    if not 1 <= day <= days[month-1] or hour > 23 or minute > 59 or second > 60:
        raise ValueError()
    nanos = int((match.group(7) or '').ljust(9,'0'))
    return year,month,day,hour,minute,second,nanos


def _resources(value):
    _fields(value,RESOURCES)
    return {name:_integer(value[name],2**64-1) for name in RESOURCES}


def validate_mailbox(data):
    """Validate finite closed producer DATA before any file mutation.

    Command references/counts/windows are structural assertions, never current
    authority, actual reservation/clock observation, original ownership or launch.
    Valid whitespace/escape spellings retain their original bytes unchanged.
    """
    try:
        if type(data) is not bytes or not 1 <= len(data) <= MAX_MAILBOX_BYTES:
            raise ValueError()
        value = strict_json(data)
        _fields(value,{'kind','profile','version','command'})
        if (value['kind'] != 'guest_mailbox' or value['profile'] != 'darwin_arm64_serial_mailbox'
                or type(value['version']) is not int or value['version'] != 1):
            raise ValueError()
        command = value['command']
        _fields(command,{'command_id','input','root','reservation','policy_version','authorization_id','lease_epoch'})
        _id(command['command_id'],'mbc_'); _id(command['authorization_id'],'authz_')
        _integer(command['policy_version'],2**64-1,1); _integer(command['lease_epoch'],2**63-1,1)
        message,root,reservation = command['input'],command['root'],command['reservation']
        _fields(message,{'tenant_id','message_id','sender_role','recipient_role','kind','body','created_at','expires_at'}, {'reply_to'})
        _id(message['tenant_id'],'ten_'); _id(message['sender_role'],'rol_'); _id(message['recipient_role'],'rol_')
        _text(message['message_id'],1024); _text(message['body'],65536)
        if message['kind'] not in ('question','bug_report','feature_request','reply','other'):
            raise ValueError()
        reply = message.get('reply_to')
        if reply is not None: _text(reply,1024)
        if message['kind'] == 'reply' and reply is None: raise ValueError()
        created,expires = _instant(message['created_at']),_instant(message['expires_at'])
        if expires <= created: raise ValueError()
        _fields(root,{'root_message_id','input_depth','limits'})
        _text(root['root_message_id'],1024)
        depth = _integer(root['input_depth'],2**32-1)
        if ((depth == 0) != (root['root_message_id'] == message['message_id'])
                or depth > 0 and message['kind'] != 'reply'):
            raise ValueError()
        limits = root['limits']
        _fields(limits,{'per_attempt','per_root','max_reply_depth','max_concurrent','issued_at','expires_at'})
        attempt,total = _resources(limits['per_attempt']),_resources(limits['per_root'])
        if not attempt['calls'] or not attempt['wall_clock_seconds'] or any(total[k] < attempt[k] for k in RESOURCES):
            raise ValueError()
        if depth+1 > _integer(limits['max_reply_depth'],2**32-1): raise ValueError()
        _integer(limits['max_concurrent'],2**32-1,1)
        issued,end = _instant(limits['issued_at']),_instant(limits['expires_at'])
        if end <= issued: raise ValueError()
        _fields(reservation,{'reservation_id','held','issued_at','expires_at'})
        _id(reservation['reservation_id'],'mrv_')
        held = _resources(reservation['held'])
        start,stop = _instant(reservation['issued_at']),_instant(reservation['expires_at'])
        if (not held['calls'] or not held['wall_clock_seconds'] or any(held[k] > attempt[k] for k in RESOURCES)
                or stop <= start or start < created or start < issued or stop > expires or stop > end):
            raise ValueError()
    except (ValueError,TypeError,UnicodeError,OverflowError):
        raise store.Refused('bounded closed mailbox input refused') from None


class MailboxInput:
    """Own one exact held read-only file; caller retains the borrowed directory.

    Neither this file nor its validated DATA supplies original Node custody,
    runtime/profile permission, current admission or completion/accounting proof.
    """
    __slots__ = ('_work','_data','_held','_deadline','_cancel','_closed')

    def __init__(self, work, data, *, deadline, cancel):
        if hasattr(self,'_work'):
            raise TypeError('mailbox input cannot be reinitialized')
        object.__setattr__(self,'_work',work)
        object.__setattr__(self,'_data',data)
        object.__setattr__(self,'_held',None)
        object.__setattr__(self,'_deadline',deadline)
        object.__setattr__(self,'_cancel',cancel)
        object.__setattr__(self,'_closed',False)
        try:
            if type(work) is not store.Directory or not work.private or deadline is None or not callable(cancel):
                raise store.Refused('private mailbox directory and original cut/cancel required')
            self._guard()
            validate_mailbox(data)
            work.create_file(MAILBOX_NAME,data,maximum=MAX_MAILBOX_BYTES)
            object.__setattr__(self,'_held',HeldBytes(work,MAILBOX_NAME,data,maximum=MAX_MAILBOX_BYTES))
            self.check_preparation()
        except BaseException:
            self.close()
            raise

    def _guard(self):
        if self._closed: raise store.Refused('closed mailbox input')
        _preparation_guard(self._deadline,self._cancel)
        if self._closed: raise store.Refused('mailbox input closed during cancellation check')

    @property
    def data(self): return self._data

    @property
    def work(self): return self._work

    @property
    def deadline(self): return self._deadline

    def is_set(self): return self._closed or bool(self._cancel())

    def check(self):
        if self._closed or self._held is None: raise store.Refused('closed or incomplete mailbox input')
        self._held.check()

    def check_preparation(self):
        self._guard(); self.check(); self._guard()

    def checked_path(self):
        self.check_preparation()
        return Path(store.ROOT) / self._work.relative / MAILBOX_NAME

    def close(self):
        if self._closed: return
        object.__setattr__(self,'_closed',True)
        if self._held is not None: self._held.close()

    def __enter__(self):
        try:
            self.check_preparation()
            return self
        except BaseException:
            self.close()
            raise

    def __exit__(self, *_): self.close()
    def __setattr__(self, name, value): raise AttributeError('mailbox input is read-only')
    def __delattr__(self, name): raise AttributeError('mailbox input is read-only')
    def __copy__(self): raise TypeError('mailbox input cannot be copied')
    def __deepcopy__(self, _): raise TypeError('mailbox input cannot be copied')
    def __reduce_ex__(self, _): raise TypeError('mailbox input cannot be serialized')
    def __init_subclass__(cls, **_): raise TypeError('mailbox input cannot be extended')
    def __repr__(self): return '<MailboxInput private untrusted data/file custody>'
