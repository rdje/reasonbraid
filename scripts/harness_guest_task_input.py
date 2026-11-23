"""Bounded task data and private file custody; no original Node authority."""
from pathlib import Path
import math
import re

from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from harness_runtime_profile import _preparation_guard

MAX_TASK_BYTES = 32768
TASK_NAME = 'task-input.json'
FIRMWARE_NAME = 'opt/reasonbraid/task-v1'
UUID = r'[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}'
INSTANT = re.compile(r'([0-9]{4}|-[0-9]{4,6}|\+[0-9]{5,6})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})(?:\.[0-9]{1,9})?Z\Z')


def _fields(value, names):
    if type(value) is not dict or set(value) != names:
        raise ValueError()


def _id(value, prefix):
    if type(value) is not str or re.fullmatch(prefix+'_'+UUID,value) is None:
        raise ValueError()


def _instant(value):
    # Chrono UTC producer values include extended years and nanoseconds. This
    # checks calendar DATA, never the live clock or an execution deadline.
    if type(value) is not str or len(value) > 33:
        raise ValueError()
    match = INSTANT.fullmatch(value)
    if match is None:
        raise ValueError()
    year,month,day,hour,minute,second = map(int,match.groups())
    if not -262143 <= year <= 262142 or not 1 <= month <= 12:
        raise ValueError()
    leap = year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)
    days = (31,29 if leap else 28,31,30,31,30,31,31,30,31,30,31)
    if not 1 <= day <= days[month-1] or hour > 23 or minute > 59 or second > 60:
        raise ValueError()


def _json_data(value):
    # Escaped invalid Unicode and overflowed JSON numbers can survive Python's
    # decoder. Participant bodies stay opaque, but must remain valid JSON DATA.
    pending = [value]
    while pending:
        item = pending.pop()
        if type(item) is str:
            item.encode('utf-8')
        elif type(item) is dict:
            pending.extend(item.keys())
            pending.extend(item.values())
        elif type(item) is list:
            pending.extend(item)
        elif type(item) in (int,float) and not math.isfinite(item):
            raise ValueError()


def _context_task(work, context):
    _fields(context,{'tenant_id','thread_id','reader_id','lease_epoch','through_version','events'})
    for name,prefix in (('tenant_id','ten'),('thread_id','thr'),('reader_id','rol')):
        _id(context[name],prefix)
    if (work['agent_role'] != context['reader_id']
            or type(context['lease_epoch']) is not int or not 1 <= context['lease_epoch'] < 2**63
            or type(context['through_version']) is not int):
        raise ValueError()
    events = context['events']
    if (type(events) is not list or not 1 <= len(events) <= 64
            or context['through_version'] != len(events)):
        raise ValueError()
    by_id = {}
    for version,event in enumerate(events,1):
        _fields(event,{'event_id','event_type','aggregate_version','committed_at','body'})
        _id(event['event_id'],'evt')
        _instant(event['committed_at'])
        if (event['event_id'] in by_id or type(event['aggregate_version']) is not int
                or event['aggregate_version'] != version or type(event['event_type']) is not str
                or not 1 <= len(event['event_type'].encode('utf-8')) <= 128
                or '\0' in event['event_type'] or type(event['body']) is not dict):
            raise ValueError()
        by_id[event['event_id']] = event
    if events[0]['event_type'] != 'thread.created':
        raise ValueError()
    target = work['target_event_id']
    if work['kind'] == 'contribute' and target is None:
        return
    if work['kind'] != 'revise':
        raise ValueError()
    _id(target,'evt')
    challenge = by_id.get(target)
    if (challenge is None or challenge['event_type'] != 'thread.challenge_posted'
            or type(challenge['body'].get('content')) is not str):
        raise ValueError()
    contribution_id = challenge['body'].get('target_event_id')
    _id(contribution_id,'evt')
    contribution = by_id.get(contribution_id)
    if (contribution is None or contribution['event_type'] != 'thread.contribution_submitted'
            or type(contribution['body'].get('content')) is not str):
        raise ValueError()


def validate_task(data):
    """Validate the closed task shape without re-encoding its original bytes."""
    try:
        if type(data) is not bytes or not 1 <= len(data) <= MAX_TASK_BYTES:
            raise store.Refused('bounded task bytes required')
        value = strict_json(data)
        if (type(value) is not dict
                or value['kind'] != 'guest_task' or value['profile'] != 'darwin_arm64_serial_task'
                or type(value['version']) is not int or value['version'] not in (1,2)):
            raise store.Refused('fixed task envelope required')
        version = value['version']
        _fields(value,{'kind','profile','version','work'} | ({'context'} if version == 2 else set()))
        work = value['work']
        _fields(work,{'kind','agent_role','subject','objective'} | ({'target_event_id'} if version == 2 else set()))
        if version == 1 and work['kind'] != 'contribute':
            raise store.Refused('fixed contribution task required')
        for name,maximum in (('agent_role',1024),('subject',4096),('objective',16384)):
            if type(work[name]) is not str or len(work[name].encode('utf-8')) > maximum:
                raise store.Refused('bounded UTF-8 task field required')
        if version == 2:
            _json_data(value)
            _context_task(work,value['context'])
    except (store.Refused,ValueError,TypeError,UnicodeError,KeyError,OverflowError):
        raise store.Refused('bounded guest task data refused') from None


class TaskInput:
    """Own one exact private read-only file, borrowing its original directory.

    The caller retains the directory and this owner through actual consumer
    cleanup. Data shape, file integrity and checked paths confer no admission,
    original-work binding, VM permission, completion proof or settlement.
    """
    __slots__ = ('_work','_data','_held','_deadline','_cancel','_closed')

    def __init__(self, work, data, *, deadline, cancel):
        if hasattr(self,'_work'):
            raise TypeError('task input cannot be reinitialized')
        object.__setattr__(self,'_work',work)
        object.__setattr__(self,'_data',data)
        object.__setattr__(self,'_held',None)
        object.__setattr__(self,'_deadline',deadline)
        object.__setattr__(self,'_cancel',cancel)
        object.__setattr__(self,'_closed',False)
        try:
            if type(work) is not store.Directory or not work.private or deadline is None or not callable(cancel):
                raise store.Refused('private task directory and original cut/cancel required')
            self._guard()
            validate_task(data)  # Before filesystem mutation.
            work.create_file(TASK_NAME,data,maximum=MAX_TASK_BYTES)
            object.__setattr__(self,'_held',HeldBytes(work,TASK_NAME,data,maximum=MAX_TASK_BYTES))
            self.check_preparation()
        except BaseException:
            self.close()
            raise

    def _guard(self):
        if self._closed:
            raise store.Refused('closed task input')
        _preparation_guard(self._deadline,self._cancel)
        if self._closed:
            raise store.Refused('task input closed during cancellation check')

    @property
    def data(self):
        return self._data  # Immutable untrusted data, including after closure.

    @property
    def work(self):
        return self._work  # Borrow, not directory lifetime or runtime authority.

    @property
    def deadline(self):
        return self._deadline  # Original cut; metadata inspection cannot renew it.

    def is_set(self):
        """The original cancellation signal; never a stopped/cleanup receipt."""
        return self._closed or bool(self._cancel())

    def check(self):
        """Inspect original held/named bytes, also after the work cut for cleanup."""
        if self._closed or self._held is None:
            raise store.Refused('closed or incomplete task input')
        self._held.check()

    def check_preparation(self):
        self._guard()
        self.check()
        self._guard()

    def checked_path(self):
        """Runtime-derived filename data; caller retains this same input owner."""
        self.check_preparation()
        return Path(store.ROOT) / self._work.relative / TASK_NAME

    def close(self):
        if self._closed:
            return
        object.__setattr__(self,'_closed',True)
        if self._held is not None:
            self._held.close()  # Claim-before-close; no native close retry.

    def __enter__(self):
        try:
            self.check_preparation()
            return self
        except BaseException:
            self.close()
            raise

    def __exit__(self, *_):
        self.close()

    def __setattr__(self, name, value):
        raise AttributeError('task input is read-only')

    def __delattr__(self, name):
        raise AttributeError('task input is read-only')

    def __copy__(self):
        raise TypeError('task input cannot be copied')

    def __deepcopy__(self, _):
        raise TypeError('task input cannot be copied')

    def __reduce_ex__(self, _):
        raise TypeError('task input cannot be serialized')

    def __init_subclass__(cls, **_):
        raise TypeError('task input cannot be extended')

    def __repr__(self):
        return '<TaskInput private untrusted data/file custody>'
