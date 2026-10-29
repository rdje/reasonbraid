"""Bounded task data and private file custody; no original Node authority."""
from pathlib import Path

from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from harness_runtime_profile import _preparation_guard

MAX_TASK_BYTES = 32768
TASK_NAME = 'task-input.json'
FIRMWARE_NAME = 'opt/reasonbraid/task-v1'


def validate_task(data):
    """Validate the closed task shape without re-encoding its original bytes."""
    try:
        if type(data) is not bytes or not 1 <= len(data) <= MAX_TASK_BYTES:
            raise store.Refused('bounded task bytes required')
        value = strict_json(data)
        if (type(value) is not dict or set(value) != {'kind','profile','version','work'}
                or value['kind'] != 'guest_task' or value['profile'] != 'darwin_arm64_serial_task'
                or type(value['version']) is not int or value['version'] != 1):
            raise store.Refused('fixed task envelope required')
        work = value['work']
        if (type(work) is not dict or set(work) != {'kind','agent_role','subject','objective'}
                or work['kind'] != 'contribute'):
            raise store.Refused('fixed contribution task required')
        for name,maximum in (('agent_role',1024),('subject',4096),('objective',16384)):
            if type(work[name]) is not str or len(work[name].encode('utf-8')) > maximum:
                raise store.Refused('bounded UTF-8 task field required')
    except (store.Refused,ValueError,TypeError,UnicodeError):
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
