"""Isolated test-only unsafe kernel baselines; never current product readers."""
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
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))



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
    # Deliberately unsafe syscalls run only in this fresh quiescent test actor.
    # The production readers no longer participate in this baseline. No watcher
    # thread, runtime or concurrent FD mutator exists during the snapshots.
    resource.setrlimit(resource.RLIMIT_NOFILE, (128, 128))
    with tempfile.TemporaryFile(dir=ROOT/'target') as canary, \
            ExitStack() as stack:
        sender, receiver = socket.socketpair()
        stack.enter_context(sender); stack.enter_context(receiver)
        receiver.setblocking(False)
        original = live()
        identity = original[canary.fileno()][0]
        sender.sendmsg([b'x'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                               array.array('i', [canary.fileno()]))])
        after_send = live()
        delivered = (receiver.recv(1) if primitive == 'recv' else os.read(receiver.fileno(), 1)) == b'x'
        after = live()
        imported = {fd: value for fd, value in after.items() if fd not in original}
        if any(value[0] != identity for value in imported.values()):
            raise AssertionError('unknown descriptor outside controlled kernel baseline')
        if any(after.get(fd) != value for fd, value in original.items()):
            raise AssertionError('an original baseline descriptor changed')
        survived = sum(inherited(fd) == identity for fd in imported)
        for fd in imported:
            os.close(fd)  # Only actual controlled-source imports in sole actor.
        remaining = live()
        rows = [{'mode':'isolated-kernel-only', 'disposition':'unsafe_syscall_baseline',
                 'data_matches':delivered, 'new_before_receive':len(set(after_send)-set(original)),
                 'imported':len(imported), 'inheritable':sum(value[1] for value in imported.values()),
                 'survived_exec':survived, 'originals_unchanged':True,
                 'drained':not any(fd in remaining for fd in imported)}]
    return {'primitive':primitive, 'platform':sys.platform, 'python':sys.version.split()[0],
            'release':os.uname().release, 'machine':os.uname().machine,
            'production_reader_association':False, 'rows':rows}


class NativeDataControlObservations(unittest.TestCase):
    def collect(self, primitive):
        flag = '--child' if primitive == 'recv' else '--child-read'
        result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, flag],
                                cwd=ROOT, capture_output=True, timeout=20)
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        value = json.loads(result.stdout)
        print(json.dumps(value, sort_keys=True))
        self.assertEqual(value['primitive'], primitive)
        self.assertFalse(value['production_reader_association'])
        self.assertEqual(len(value['rows']), 1)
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

    def test_isolated_kernel_recv_baseline_is_not_a_production_reader(self):
        self.collect('recv')

    def test_isolated_kernel_read_baseline_is_not_a_production_reader(self):
        self.collect('read')


if __name__ == '__main__':
    if sys.argv[1:] in (['--child'], ['--child-read']):
        primitive = 'recv' if sys.argv[1] == '--child' else 'read'
        print(json.dumps(observations(primitive), sort_keys=True))
    else:
        unittest.main()
