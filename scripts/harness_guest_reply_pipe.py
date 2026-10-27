"""Fixed stdio2 pipe ownership before threads; no Node or spending authority."""
import fcntl
import os
import signal
import stat
import threading
import sys

from harness_guest_input_capsule import _PrivateOwner, _startup
import harness_private_store as store

_claimed = False
_claim_lock = threading.RLock()

def report_private_error(message):
    """Fixed private diagnostics never write to a read-only reply slot."""
    try:
        if fcntl.fcntl(2,fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY:
            print(message,file=sys.stderr)
    except (OSError,ValueError):
        pass


def _pin(fd):
    held = os.fstat(fd)
    if not stat.S_ISFIFO(held.st_mode) or held.st_uid != os.geteuid():
        raise store.Refused('original private reply pipe required')
    return held.st_dev,held.st_ino,held.st_mode,held.st_uid


def _raise(failures):
    if len(failures) == 1:
        raise failures[0]
    if failures:
        raise BaseExceptionGroup('reply pipe adoption failures',failures)


class _ReplyPipe(_PrivateOwner):
    __slots__ = ('_fd','_pin','_lock','_close_error')

    def __init__(self):
        raise TypeError('fixed stdio reply-pipe factory required')

    @classmethod
    def from_stdio(cls):
        """Duplicate only fixed slot2 before threads, retaining its stdio owner.

        This checks local shape/role, not creator origin. The actual original
        Node launcher supplies that role; copied labels cannot authenticate it.
        """
        if cls not in (GuestReplyReader,GuestReplyWriter):
            raise TypeError('fixed reply reader or writer required')
        global _claimed
        with _claim_lock:
            if _claimed:
                raise store.Refused('fixed reply-pipe slot already attempted')
            _claimed = True
        _startup()
        owner = object.__new__(cls)
        for name,value in (('_fd',-1),('_pin',None),('_lock',threading.RLock()),('_close_error',None)):
            object.__setattr__(owner,name,value)
        if cls is GuestReplyReader:
            object.__setattr__(owner,'_receipt_attempted',False)
        try:
            original = _pin(2)
            if fcntl.fcntl(2,fcntl.F_GETFL) & os.O_ACCMODE != cls._access:
                raise store.Refused('fixed reply-pipe access role required')
            # No pending Python signal may strand an untracked duplicate. The
            # factory is main-thread-only, before any watcher/query/exec.
            saved = signal.pthread_sigmask(signal.SIG_BLOCK,
                signal.valid_signals()-{signal.SIGKILL,signal.SIGSTOP})
            failures = []
            try:
                os.set_inheritable(2,False)
                os.set_blocking(2,False)
                fd = os.dup(2)
                object.__setattr__(owner,'_fd',fd)
                os.set_inheritable(fd,False)
                os.set_blocking(fd,False)
                object.__setattr__(owner,'_pin',original)
                owner.check()
                if _pin(2) != original:
                    raise store.Refused('original reply-pipe slot changed')
            except BaseException as error:
                failures.append(error)
            try:
                signal.pthread_sigmask(signal.SIG_SETMASK,saved)
            except BaseException as error:
                failures.append(error)
            _raise(failures)
            return owner
        except BaseException as error:
            try:
                owner.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('reply pipe adoption and cleanup failed',[error,cleanup]) from None
            raise

    def check(self):
        """Local held-descriptor inspection only, never a live work permit."""
        with self._lock:
            if self._close_error is not None:
                raise store.Refused('reply pipe cleanup unconfirmed')
            if (self._fd < 0 or _pin(self._fd) != self._pin
                    or os.get_inheritable(self._fd) or os.get_blocking(self._fd)
                    or fcntl.fcntl(self._fd,fcntl.F_GETFL) & os.O_ACCMODE != self._access):
                raise store.Refused('original held reply pipe required')

    def close(self):
        """Claim before close; retain ambiguous error and never retry a number."""
        with self._lock:
            if self._close_error is not None:
                raise store.Refused('reply pipe cleanup unconfirmed') from None
            if self._fd >= 0:
                fd = self._fd
                object.__setattr__(self,'_fd',-1)
                try:
                    os.close(fd)
                except BaseException as error:
                    object.__setattr__(self,'_close_error',error)
                    raise

    def __repr__(self):
        return '<GuestReplyPipe private fixed-stdio owner>'


class GuestReplyReader(_ReplyPipe):
    __slots__ = ('_receipt_attempted',)
    _access = os.O_RDONLY

    def __init_subclass__(cls,**kwargs):
        raise TypeError('reply reader cannot be extended')


class GuestReplyWriter(_ReplyPipe):
    __slots__ = ()
    _access = os.O_WRONLY

    def __init_subclass__(cls,**kwargs):
        raise TypeError('reply writer cannot be extended')
