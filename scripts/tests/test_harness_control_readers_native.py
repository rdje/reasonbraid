"""Current raw consumers refuse native rights; no Node/worker outcome receipt."""
import array
from contextlib import ExitStack
import json
import os
from pathlib import Path
import resource
import socket
import stat
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT/'scripts'), str(ROOT/'scripts/tests')]
from harness_fixture_worker import _read
from harness_guest_notice_parent import GuestNoticeParent
from harness_raw_read_attempt import RawReadFailure
from harness_worker_control import prepare_channel
from harness_worker_parent import ParentWatch
from project_env import local_directory
from test_harness_data_control_native import live


def exec_count(identity):
    # Ordinary exec, no pass_fds or FD selector. Only this fresh observer's own
    # inherited table is inspected; it opens no copy of the test canary.
    code = '''import errno,os,stat,sys
identity=tuple(map(int,sys.argv[1:]));count=0
for name in os.listdir('/dev/fd'):
    try: held=os.fstat(int(name))
    except OSError as error:
        if error.errno!=errno.EBADF: raise
    else:
        if (held.st_dev,held.st_ino,stat.S_IFMT(held.st_mode))==identity: count+=1
print(count)
'''
    result = subprocess.run([sys.executable, '-I', '-B', '-S', '-c', code,
                             *map(str, identity)], cwd=ROOT, close_fds=False,
                            capture_output=True, timeout=5)
    if result.returncode or result.stderr:
        raise AssertionError((result.returncode, result.stdout, result.stderr))
    return int(result.stdout)


def failures(error, seen=None):
    seen = set() if seen is None else seen
    if id(error) in seen:
        return []
    seen.add(id(error))
    values = [error] if isinstance(error, RawReadFailure) else []
    children = error.exceptions if isinstance(error, BaseExceptionGroup) else ()
    for child in (*children, error.__cause__, error.__context__):
        if child is not None:
            values.extend(failures(child, seen))
    return values


def current(mode):
    base = local_directory(ROOT, 'target/harness-current-reader-tests')
    assert not (base/'.git').exists()
    limit = resource.getrlimit(resource.RLIMIT_NOFILE)
    with tempfile.TemporaryFile(dir=base) as canary, ExitStack() as stack:
        sender, receiver = socket.socketpair()
        stack.enter_context(sender); stack.enter_context(receiver)
        prepare_channel(receiver)
        pin = os.fstat(canary.fileno())
        identity = (pin.st_dev, pin.st_ino, stat.S_IFMT(pin.st_mode))
        assert exec_count(identity) == 0
        os.set_inheritable(canary.fileno(), True)
        try:
            assert exec_count(identity) == 1
        finally:
            os.set_inheritable(canary.fileno(), False)
        assert exec_count(identity) == 0
        # Test-actor snapshots only before any watcher exists, and after the
        # actual thread/helper joins. No concurrent parent census or FD sweep.
        before = live()
        watcher, errors = None, []
        payload = b'\0\0\0\x01x' if mode == 'source-framed' else b'x'
        try:
            if mode.startswith('source'):
                watcher = ParentWatch(receiver, deadline=time.monotonic()+5)
                if mode == 'source-framed':
                    watcher.arm(deadline=time.monotonic()+4)
            elif mode == 'guest-unarmed':
                watcher = GuestNoticeParent(receiver, deadline=time.monotonic()+5)
            sender.sendmsg([payload], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                       array.array('i', [canary.fileno()]))])
            if watcher is None:
                try:
                    _read(receiver, len(payload), time.monotonic()+3)
                except BaseException as error:
                    errors.append(error)
                else:
                    raise AssertionError('rights preparation returned bytes')
            else:
                if not watcher.cancel.wait(3):
                    raise AssertionError('current watcher did not refuse rights')
                assert not watcher.available.is_set()
        finally:
            if watcher is not None:
                try:
                    watcher.close()
                except BaseException as error:
                    errors.append(error)
                assert watcher.reader_closed and not watcher._thread.is_alive()
        after = live()  # Sole test actor again; every helper already consumed.
        imported = {fd: value for fd, value in after.items() if fd not in before}
        assert not imported, 'current parent imported or stranded descriptors'
        assert all(after.get(fd) == value for fd, value in before.items())
        assert exec_count(identity) == 0
        assert resource.getrlimit(resource.RLIMIT_NOFILE) == limit
        evidence = [failure for error in errors for failure in failures(error)]
        assert evidence and all(item.complete and item.records for item in evidence)
        return {'mode':mode, 'refused':True, 'frame_published':False,
                'parent_imports':len(imported), 'exec_survivors':0,
                'originals_unchanged':True, 'parent_limit_unchanged':True,
                'joined_helpers_consumed':True, 'private_failure_statuses':[item.status for item in evidence]}


class CurrentNativeReaderControls(unittest.TestCase):
    def test_all_current_raw_consumers_refuse_rights_before_data_or_exec(self):
        for mode in ('preparation', 'source-unarmed', 'source-framed', 'guest-unarmed'):
            result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--current', mode],
                                    cwd=ROOT, capture_output=True, timeout=12)
            self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
            row = json.loads(result.stdout)
            self.assertEqual(row['mode'], mode)
            self.assertTrue(row['refused'])
            self.assertEqual((row['parent_imports'], row['exec_survivors']), (0, 0))
            print(json.dumps(row, sort_keys=True))


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--current':
        assert sys.argv[2] in ('preparation', 'source-unarmed', 'source-framed', 'guest-unarmed')
        print(json.dumps(current(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
