"""Observe actual control readers; collection success is not safe-receipt proof."""
import array
from contextlib import ExitStack
import json
import os
from pathlib import Path
import resource
import selectors
import socket
import stat
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))

from harness_fixture_worker import _read
from harness_guest_notice_parent import GuestNoticeParent
from harness_worker_control import prepare_channel
from harness_worker_parent import ParentWatch


def live():
    result = {}
    for fd in range(128):
        try:
            held = os.fstat(fd)
        except OSError:
            continue
        result[fd] = ((held.st_dev, held.st_ino, stat.S_IFMT(held.st_mode)),
                      os.get_inheritable(fd))
    return result


def inherited(fd):
    # Normal exec policy, without pass_fds or changing the received FD's flags.
    code = '''import json,os,stat,sys
try:
    held=os.fstat(int(sys.argv[1]))
except OSError:
    print('null')
else:
    print(json.dumps([held.st_dev,held.st_ino,stat.S_IFMT(held.st_mode)]))
'''
    result = subprocess.run([sys.executable, '-I', '-B', '-S', '-c', code, str(fd)],
                            cwd=ROOT, close_fds=False, capture_output=True, timeout=5)
    if result.returncode:
        raise AssertionError((result.returncode, result.stdout, result.stderr))
    value = json.loads(result.stdout)
    return None if value is None else tuple(value)


def observations(primitive):
    resource.setrlimit(resource.RLIMIT_NOFILE, (128, 128))
    rows = []
    for mode in ('preparation', 'source-unarmed', 'source-framed', 'guest-unarmed'):
        with tempfile.TemporaryFile(dir=ROOT/'target') as canary, ExitStack() as stack:
            sender, receiver = socket.socketpair()
            stack.enter_context(sender)
            stack.enter_context(receiver)
            prepare_channel(receiver)
            original = live()
            identity = original[canary.fileno()][0]
            # Pause the actual watcher just before its native receive. Its own
            # selector is already open, and the independent census can exclude
            # that auxiliary FD. No frame, syscall result or grant is forged.
            registered, entered, proceed = (threading.Event() for _ in range(3))
            native_register = selectors.DefaultSelector.register
            def register(selector, *args, **kwargs):
                result = native_register(selector, *args, **kwargs)
                registered.set()
                return result
            native_receive = socket.socket.recv
            def receive(sock, *args, **kwargs):
                if sock is receiver:
                    entered.set()
                    if not proceed.wait(2):
                        raise AssertionError('native receive scheduling timed out')
                if sock is receiver and primitive == 'read':
                    assert len(args) == 1 and not kwargs
                    return os.read(sock.fileno(), args[0])
                return native_receive(sock, *args, **kwargs)
            watcher = None
            payload = b'\x00\x00\x00\x01x' if mode == 'source-framed' else b'x'
            try:
                with patch.object(socket.socket, 'recv', receive), \
                        patch.object(selectors.DefaultSelector, 'register', register):
                    if mode.startswith('source'):
                        watcher = ParentWatch(receiver, deadline=time.monotonic()+5)
                        if mode == 'source-framed':
                            watcher.arm(deadline=time.monotonic()+4)
                    elif mode == 'guest-unarmed':
                        watcher = GuestNoticeParent(receiver, deadline=time.monotonic()+5)
                    if mode == 'preparation':
                        proceed.set()
                        before_receive = live()
                    else:
                        if not registered.wait(2):
                            raise AssertionError('original watcher selector not registered')
                        before_receive = live()
                    sender.sendmsg([payload], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                               array.array('i', [canary.fileno()]))])
                    if watcher is None:
                        after_send = live()
                        delivered = _read(receiver, len(payload), time.monotonic()+2) == payload
                        disposition = 'preparation_bytes'
                    else:
                        if not entered.wait(2):
                            raise AssertionError('original watcher did not reach native receive')
                        after_send = live()
                        proceed.set()
                        event = watcher.available if mode == 'source-framed' else watcher.cancel
                        if not event.wait(2):
                            raise AssertionError('original watcher did not consume input')
                        delivered = (watcher.frame == b'x' if mode == 'source-framed'
                                     else watcher.reason == 'unexpected_input')
                        disposition = 'framed_bytes' if mode == 'source-framed' else watcher.reason
            finally:
                proceed.set()
                if watcher is not None:
                    watcher.close()  # Join before examining/draining test duplicates.
            after = live()
            imported = {fd: value for fd, value in after.items() if fd not in before_receive}
            if any(value[0] != identity for value in imported.values()):
                raise AssertionError('unknown descriptor outside actual controlled source')
            if any(after.get(fd) != value for fd, value in original.items()):
                raise AssertionError('an original held descriptor changed')
            inherited_count = sum(inherited(fd) == identity for fd in imported)
            for fd in imported:
                os.close(fd)
            remaining = live()
            rows.append({'mode': mode, 'disposition': disposition, 'data_matches': delivered,
                         'new_before_receive': len(set(after_send)-set(before_receive)),
                         'imported': len(imported),
                         'inheritable': sum(value[1] for value in imported.values()),
                         'survived_exec': inherited_count,
                         'originals_unchanged': True,
                         'drained': not any(fd in remaining for fd in imported)})
    return {'primitive': primitive, 'platform': sys.platform, 'python': sys.version.split()[0],
            'release': os.uname().release, 'machine': os.uname().machine, 'rows': rows}


class NativeDataControlObservations(unittest.TestCase):
    def collect(self, primitive):
        flag = '--child' if primitive == 'recv' else '--child-read'
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, flag],
                                cwd=ROOT, capture_output=True, timeout=20)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        value = json.loads(result.stdout)
        print(json.dumps(value, sort_keys=True))
        self.assertEqual(value['primitive'], primitive)
        self.assertEqual(len(value['rows']), 4)
        for row in value['rows']:
            with self.subTest(primitive=primitive, mode=row['mode']):
                self.assertTrue(row['data_matches'])
                self.assertEqual(row['new_before_receive'], 0)
                self.assertTrue(row['originals_unchanged'])
                self.assertTrue(row['drained'])
                self.assertIn(row['imported'], (0, 1))
                self.assertLessEqual(row['survived_exec'], row['inheritable'])
                self.assertLessEqual(row['inheritable'], row['imported'])
        # Both counts remain observations. Neither passing collection promotes
        # a byte primitive, raw API or old fixed main to safe production use.

    def test_actual_readers_and_exec_disposition_are_observed_without_safety_promotion(self):
        self.collect('recv')

    def test_actual_read_syscall_candidate_is_collected_without_safety_promotion(self):
        self.collect('read')


if __name__ == '__main__':
    if sys.argv[1:] in (['--child'], ['--child-read']):
        primitive = 'recv' if sys.argv[1] == '--child' else 'read'
        print(json.dumps(observations(primitive), sort_keys=True))
    else:
        unittest.main()
