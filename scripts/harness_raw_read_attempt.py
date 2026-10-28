"""Fixed raw-read launcher; data/cleanup custody, no call authority.

Each borrow has one exclusive read owner. A pending exception retains that
owner and every still-held resource; callers must consume it before releasing
their reader scope. No native socket receive or parent FD census occurs here.
"""
import errno
import fcntl
import math
import os
import selectors
import socket
import stat
import subprocess
import threading
import time
import uuid

import harness_private_store as store
import harness_raw_read_protocol as wire
from harness_owned_child import available, exited_unreaped, kill_and_reap
from harness_runtime_dependencies import Executable
from harness_runtime_profile import metadata_stamp

SCRIPT = 'harness_raw_read_helper.py'


class RawReadCancelled(store.Refused):
    """Original caller cancellation, not a helper cleanup receipt."""


class RawReadExpired(store.Refused):
    """Original caller cut expired, not a renewed helper work lifetime."""


def _admitted(deadline, cancel):
    if type(deadline) not in (int, float) or not math.isfinite(deadline):
        raise store.Refused('original raw read deadline invalid')
    if time.monotonic() >= deadline:
        raise RawReadExpired('original raw read deadline expired')
    if cancel is not None:
        if not callable(getattr(cancel, 'is_set', None)):
            raise store.Refused('raw read cancellation signal required')
        if cancel.is_set():
            raise RawReadCancelled('original raw read cancelled')


def _raise_errors(errors):
    if len(errors) == 1:
        raise errors[0]
    if errors:
        raise BaseExceptionGroup('raw read and cleanup failures', list(errors)) from None


def _lost_wait(error, seen=None):
    seen = set() if seen is None else seen
    if id(error) in seen:
        return False
    seen.add(id(error))
    if isinstance(error, OSError) and error.errno == errno.ECHILD:
        return True
    children = error.exceptions if isinstance(error, BaseExceptionGroup) else ()
    return any(_lost_wait(value, seen) for value in
               (*children, error.__cause__, error.__context__) if value is not None)


class RawReadFailure(store.Refused):
    """Private helper diagnostic data, never reconstructed native exceptions."""

    def __init__(self, result):
        super().__init__('isolated raw read refused')
        self.status, self.records = result.status, result.errors
        self.complete = result.status != wire.INCOMPLETE


class RawReadCleanupPending(RuntimeError):
    """The original attempt remains held; retry cleanup, never the read."""

    def __init__(self, attempt):
        super().__init__('original raw read cleanup remains owned')
        self.attempt = attempt

    @property
    def errors(self):
        return tuple(self.attempt.errors)

    @property
    def child(self):
        return self.attempt.child

    def finish_cleanup(self):
        """Consume the exact child/resources, retaining historical first causes.

        A lost wait or reaped-but-unconfirmed cleanup stays pending without a
        second signal/wait. Native close failures are never retried by number.
        Restoring a held socket mode may be retried after confirmed reaping.
        """
        self.attempt.finish_cleanup()


class RawReadBorrow:
    """Noninheritable reader FD retained independently of the writer's socket.

    Construct before a watcher thread starts, then join it before close. Holding
    a Python reference alone does not keep a closed socket's native FD alive.
    The caller exclusively owns reads/shared file-status flags during a read.
    """

    def __init__(self, channel):
        if (type(channel) is not socket.socket or channel.family != socket.AF_UNIX
                or channel.type != socket.SOCK_STREAM or channel.getsockname() not in ('', b'')):
            raise store.Refused('original anonymous raw socket required')
        self.channel = channel
        self.fd = os.dup(channel.fileno())
        self._active = None
        self._lock = threading.Lock()
        try:
            os.set_inheritable(self.fd, False)
            self.pin = self._pin()
            self.flags = fcntl.fcntl(self.fd, fcntl.F_GETFL)
        except BaseException:
            fd, self.fd = self.fd, -1
            os.close(fd)
            raise

    def _pin(self):
        metadata = os.fstat(self.fd)
        if (not stat.S_ISSOCK(metadata.st_mode) or metadata.st_uid != os.geteuid()
                or os.get_inheritable(self.fd)):
            raise store.Refused('held noninheritable raw read borrow required')
        return metadata.st_dev, metadata.st_ino, stat.S_IFMT(metadata.st_mode), metadata.st_uid

    def check(self, *, receiving=False):
        if self.fd < 0 or self._pin() != self.pin:
            raise store.Refused('original raw read borrow changed')
        flags = fcntl.fcntl(self.fd, fcntl.F_GETFL)
        allowed = (self.flags, self.flags | os.O_NONBLOCK) if receiving else (self.flags,)
        if flags not in allowed:
            raise store.Refused('original raw read mode changed')

    def read(self, minimum, maximum, *, deadline, cancel=None):
        """Return only data/partial EOF after actual helper consumption.

        Bounds are private byte data. An exception may own pending cleanup;
        neither failure nor retry creates another read or a fresh caller cut.
        """
        wire.bounds(minimum, maximum)
        _admitted(deadline, cancel)
        if not self._lock.acquire(blocking=False):
            raise store.Refused('raw read borrow already has an attempt')
        try:
            self.check()
        except BaseException:
            self._lock.release()
            raise
        attempt = _Attempt(self, minimum, maximum, deadline, cancel)
        self._active = attempt
        return attempt.run()

    def _finished(self, attempt):
        if self._active is attempt:
            self._active = None
            self._lock.release()

    def close(self):
        active = self._active
        if active is not None:
            raise active.pending
        if not self._lock.acquire(blocking=False):
            raise store.Refused('raw read borrow is in use')
        try:
            fd, self.fd = self.fd, -1  # Claim first; never retry an ambiguous close.
            if fd >= 0:
                os.close(fd)
        finally:
            self._lock.release()


class _Attempt:
    def __init__(self, borrow, minimum, maximum, deadline, cancel):
        self.borrow, self.minimum, self.maximum = borrow, minimum, maximum
        self.deadline, self.cancel = deadline, cancel
        self.child = None
        self.builder = None
        self.root = self.scripts = self.program = self.work = None
        self.source = -1
        self.pipes = {}
        self.errors = []
        self.pending = RawReadCleanupPending(self)
        self.consumed = self.done = False
        self.uncertain = None
        self.running = True
        self._cleanup_lock = threading.Lock()

    def remember(self, error):
        if error is not self.pending and not any(prior is error for prior in self.errors):
            self.errors.append(error)

    def _source_check(self):
        self.root.check()
        with store.Directory.root() as named:
            if not self.root.still_named_by(named):
                raise store.Refused('original raw helper repository changed')
        self.scripts.check()
        if not self.scripts.still_named_by(self.root):
            raise store.Refused('original raw helper source directory changed')
        held = store.validate(self.source, self.root.device, directory=False, private=False)
        named = os.stat(SCRIPT, dir_fd=self.scripts.fd, follow_symlinks=False)
        if (not stat.S_ISREG(named.st_mode) or metadata_stamp(held) != self.source_stamp
                or metadata_stamp(named) != self.source_stamp or held.st_mode != self.source_mode):
            raise store.Refused('original fixed raw helper source changed')

    def _check(self, *, receiving=False):
        self.borrow.check(receiving=receiving)
        self._source_check()
        self.program.check()
        self.work.check()
        if not self.work.still_named_by(self.root):
            raise store.Refused('original private raw helper work changed')

    def _pipe(self, prefix):
        read, write = os.pipe()
        self.pipes[prefix+'_read'], self.pipes[prefix+'_write'] = read, write
        for fd in (read, write):
            os.set_inheritable(fd, False)
            os.set_blocking(fd, False)

    def _close_pipe(self, role):
        fd = self.pipes.pop(role, None)
        if fd is not None:
            try:
                os.close(fd)
            except BaseException as error:
                self.remember(error)
                self.uncertain = error

    def _launch(self):
        _admitted(self.deadline, self.cancel)
        available()
        self.borrow.check()
        self.root = store.Directory.root()
        self.scripts = self.root.walk('scripts')
        self.source = os.open(SCRIPT, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC | os.O_NONBLOCK,
                              dir_fd=self.scripts.fd)
        metadata = store.validate(self.source, self.root.device, directory=False, private=False)
        if not 0 < metadata.st_size <= 1024*1024:
            raise store.Refused('bounded fixed raw helper source required')
        self.source_stamp, self.source_mode = metadata_stamp(metadata), metadata.st_mode
        self.program = Executable('worker-python')
        self.work = self.root.walk('.project-data/raw-read-attempts/'+uuid.uuid4().hex,
                                   create=True, private=True)
        self._pipe('request')
        self._pipe('result')
        request = wire.request_frame(self.minimum, self.maximum)
        if os.write(self.pipes['request_write'], request) != len(request):
            raise store.Refused('complete private raw read request required')
        path = store.ROOT/self.work.relative
        self.builder = {
            'args': [str(self.program.path), '-I', '-B', '-S', str(store.ROOT/'scripts'/SCRIPT)],
            'cwd': path,
            'env': {'PATH': os.defpath, 'LANG': 'C', 'HOME': str(path), 'TMPDIR': str(path)},
            'stdin': self.borrow.fd, 'stdout': self.pipes['result_write'],
            'stderr': self.pipes['request_read'], 'close_fds': True, 'start_new_session': True,
        }
        self._check()
        _admitted(self.deadline, self.cancel)
        self.child = subprocess.Popen(**self.builder)
        self._close_pipe('request_read')
        self._close_pipe('result_write')
        if self.uncertain is not None:
            raise self.pending
        self._check(receiving=True)

    def _collect(self):
        data = bytearray()
        limit = wire.RESULT_HEADER+wire.MAX_DIAGNOSTIC
        with selectors.DefaultSelector() as selector:
            fd = self.pipes['result_read']
            selector.register(fd, selectors.EVENT_READ)
            while True:
                _admitted(self.deadline, self.cancel)
                if not selector.select(min(.02, max(0, self.deadline-time.monotonic()))):
                    continue
                try:
                    part = os.read(fd, min(4096, limit+1-len(data)))
                except (BlockingIOError, InterruptedError):
                    continue
                if not part:
                    return bytes(data)
                data.extend(part)
                if len(data) > limit:
                    raise store.Refused('private raw read response exceeds bound')

    def _wait(self):
        while True:
            _admitted(self.deadline, self.cancel)
            # Observation retains the exact PID; only this attempt may reap it.
            if exited_unreaped(self.child):
                self.child.wait()
                if self.child.returncode is None:
                    raise store.Refused('raw helper wait did not confirm consumption')
                self.consumed = True
                return
            time.sleep(min(.01, max(0, self.deadline-time.monotonic())))

    def _restore(self):
        self.borrow.check(receiving=True)
        if fcntl.fcntl(self.borrow.fd, fcntl.F_GETFL) != self.borrow.flags:
            fcntl.fcntl(self.borrow.fd, fcntl.F_SETFL, self.borrow.flags)
        self.borrow.check()

    def _release(self):
        # Called only with no child or its actual consumption confirmed. Keep
        # the borrow/resources for recovery if restoring shared mode fails.
        try:
            self._restore()
        except BaseException as error:
            self.remember(error)
            raise self.pending from error
        for role in tuple(self.pipes):
            self._close_pipe(role)
        fd, self.source = self.source, -1
        if fd >= 0:
            try:
                os.close(fd)
            except BaseException as error:
                self.remember(error)
                self.uncertain = error
        for name in ('work', 'program', 'scripts', 'root'):
            owner = getattr(self, name)
            setattr(self, name, None)
            if owner is not None:
                try:
                    owner.close()
                except BaseException as error:
                    self.remember(error)
                    self.uncertain = error
        if self.uncertain is not None:
            raise self.pending from self.uncertain
        self.done = True
        self.borrow._finished(self)

    def finish_cleanup(self):
        if self.running or not self._cleanup_lock.acquire(blocking=False):
            raise store.Refused('join the raw reader before retrying its cleanup')
        try:
            self._finish_cleanup()
        finally:
            self._cleanup_lock.release()

    def _finish_cleanup(self):
        if self.done:
            return
        # End cancellation before any kill. This role is a writer, not a
        # Popen stderr output stream. Never communicate() with the wrong role.
        self._close_pipe('request_write')
        if self.child is not None and not self.consumed:
            if self.child.returncode is not None:
                self.uncertain = self.uncertain or store.Refused('raw helper wait ownership changed')
            elif self.uncertain is None or not _lost_wait(self.uncertain):
                try:
                    kill_and_reap(self.child)
                except BaseException as error:
                    self.remember(error)
                    if self.child.returncode is not None or _lost_wait(error):
                        self.uncertain = error
                    raise self.pending from error
                if self.child.returncode is None:
                    error = store.Refused('raw helper cleanup did not confirm consumption')
                    self.remember(error)
                    raise self.pending from error
                self.consumed = True
        if self.child is not None and not self.consumed:
            self.remember(self.uncertain)
            raise self.pending from self.uncertain
        if self.uncertain is not None:
            raise self.pending from self.uncertain
        self._release()

    def run(self):
        try:
            return self._run()
        finally:
            self.running = False

    def _run(self):
        result = None
        try:
            self._launch()
            response = self._collect()  # Drain even a large error before wait.
            self._wait()
            self._check(receiving=True)
            result = wire.parse_result(response, self.minimum, self.maximum)
            if result.status not in (wire.DATA, wire.EOF):
                self.remember(RawReadFailure(result))
            expected = 1 if result.status in (wire.ERROR, wire.INCOMPLETE) else 0
            if self.child.returncode != expected:
                raise store.Refused('raw helper response and actual exit disagree')
        except BaseException as error:
            self.remember(error)
            if _lost_wait(error):
                self.uncertain = error
        self._finish_cleanup()
        try:
            _admitted(self.deadline, self.cancel)  # Original cut, after cleanup.
        except BaseException as error:
            self.remember(error)
        _raise_errors(self.errors)
        return result
