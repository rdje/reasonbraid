"""Actual slot0 ownership via harness_startup_rights.py; before fixed-main wiring."""
import array
import copy
import errno
import json
import os
from pathlib import Path
import resource
import selectors
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))

import harness_data_control as module
import harness_private_store as store


def live():
    result = {}
    for fd in range(256):
        try:
            held = os.fstat(fd)
        except OSError:
            continue
        result[fd] = ((held.st_dev, held.st_ino, stat.S_IFMT(held.st_mode)),
                      os.get_inheritable(fd))
    return result


def exec_has(fd):
    code = '''import os,sys
try: os.fstat(int(sys.argv[1]))
except OSError: raise SystemExit(0)
raise SystemExit(1)
'''
    result = subprocess.run([sys.executable, '-I', '-B', '-S', '-c', code, str(fd)],
                            cwd=ROOT, close_fds=False, capture_output=True, timeout=5)
    if result.returncode not in (0, 1):
        raise AssertionError((result.returncode, result.stdout, result.stderr))
    return result.returncode == 1


def run_case(case):
    resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    saved = os.dup(0)
    sender, bootstrap = socket.socketpair()
    incoming, node_write = os.pipe()
    node_read, outgoing = os.pipe()
    originals = (incoming, node_write, node_read, outgoing)
    for fd in originals:
        os.set_blocking(fd, False)
    owner = None
    released = set()
    with tempfile.TemporaryFile(dir=ROOT/'target') as canary:
        try:
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            before = live()
            identities = {before[fd][0] for fd in (*originals, canary.fileno())}
            rights = [incoming, outgoing]
            body = module.BOOTSTRAP
            if case == 'extra': rights.append(incoming)
            elif case == 'truncated': rights *= 32
            elif case == 'missing': rights = []
            elif case == 'swapped': rights.reverse()
            elif case == 'regular': rights[0] = canary.fileno()
            elif case == 'same-pipe': rights = [incoming, node_write]
            elif case == 'blocking': os.set_blocking(incoming, True)
            elif case == 'prefix': body = b'!'+body[1:]
            elif case in ('partial', 'deadline'): body = body[:1]
            first = body[:1] if case == 'later' else body
            sender.sendmsg([first], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                     array.array('i', rights))] if rights else [])
            if case == 'later':
                sender.sendmsg([body[1:]], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                           array.array('i', rights*32))])
            if case != 'deadline': sender.shutdown(socket.SHUT_WR)
            failures = []
            failure_details = []
            mark_native = os.set_inheritable
            def mark(fd, flag):
                mark_native(fd, flag)
                if case == 'mark-error' and fd not in before:
                    raise KeyboardInterrupt('controlled mark interruption')
            mask = signal.pthread_sigmask(signal.SIG_BLOCK, set())
            started = time.monotonic()
            with patch.object(os, 'set_inheritable', side_effect=mark):
                try:
                    owner = module.FixedDataControl.from_stdio()
                except BaseException as error:
                    failures.append(type(error).__name__)
                    failure_details.append(''.join(traceback.format_exception(error)))
            assert signal.pthread_sigmask(signal.SIG_BLOCK, set()) == mask
            elapsed = time.monotonic()-started
            if case == 'deadline': assert 5 <= elapsed < 8, elapsed
            adopted = live()
            actual = {fd: value for fd, value in adopted.items() if fd not in before}
            if any(value[0] not in identities for value in actual.values()):
                raise AssertionError('unknown imported descriptor')
            if any(adopted.get(fd, (None,))[0] != value[0] for fd, value in before.items()):
                raise AssertionError('original held descriptor changed')
            if os.get_inheritable(0):
                raise AssertionError('bootstrap stdio still inheritable')
            positive = case in ('valid', 'close-errors', 'close-reuse')
            alias_accepted = False
            if positive:
                assert not failures and owner is not None, failure_details
                owner.check()
                assert len(actual) == 2
                assert all(not value[1] and not exec_has(fd) for fd, value in actual.items())
                for operation in (module.FixedDataControl, module.FixedDataControl.from_stdio,
                                  lambda: copy.copy(owner)):
                    try: operation()
                    except (TypeError, store.Refused): pass
                    else: raise AssertionError('recreated private control')
                owner.check()
                # Both active directions are real pipes; no socket read is used.
                for invalid in (b'x'*(module.MAX_FRAME_BYTES+5),
                                memoryview(array.array('Q', [0]*1024)),
                                memoryview(b'abcd')[::2]):
                    try: owner.send(invalid)
                    except store.Refused: pass
                    else: raise AssertionError('unbounded or non-byte control write')
                os.write(node_write, b'original input')
                assert owner.recv(14) == b'original input'
                assert owner.send(b'original output') == 15
                assert os.read(node_read, 15) == b'original output'
                os.close(node_write)
                released.add(node_write)
                assert owner.recv(1) == b''
                read_fd, write_fd = owner.fileno(), owner.write_fileno()
                os.close(outgoing)  # Node releases its published child-end copy.
                released.add(outgoing)
                # An actual selector borrow remains live while close requests
                # cancellation. The read FD stays held until explicit join.
                entered, stop = threading.Event(), threading.Event()
                watcher_errors = []
                def watch():
                    try:
                        with selectors.DefaultSelector() as selector:
                            selector.register(owner, selectors.EVENT_READ)
                            entered.set()
                            stop.wait(2)
                            assert os.fstat(read_fd).st_ino == os.fstat(incoming).st_ino
                    except BaseException as error:
                        watcher_errors.append(error)
                watcher = threading.Thread(target=watch)
                watcher.start()
                assert entered.wait(2)
                native_close = os.close
                close_errors, foreign = [], []
                def close(fd):
                    native_close(fd)
                    if fd in (read_fd, write_fd):
                        error = OSError(errno.EIO, 'controlled released close failure')
                        close_errors.append(error)
                        if case == 'close-reuse' and fd == write_fd:
                            os.dup2(canary.fileno(), fd, inheritable=False)
                            foreign.append(fd)
                        raise error
                try:
                    with patch.object(os, 'close', side_effect=close if case.startswith('close-') else native_close):
                        try: owner.close()
                        except OSError as error: assert error is close_errors[0]
                        assert os.read(node_read, 1) == b''  # Original write-end EOF.
                        assert os.fstat(read_fd)
                        stop.set()
                        watcher.join()
                        assert not watcher_errors, watcher_errors
                        try: owner.finish()
                        except BaseExceptionGroup as error:
                            assert list(error.exceptions) == close_errors
                        # Repeated finish must never close reused numeric slots.
                        try: owner.finish()
                        except BaseExceptionGroup as error:
                            assert list(error.exceptions) == close_errors
                        if foreign:
                            assert os.fstat(foreign[0]).st_ino == os.fstat(canary.fileno()).st_ino
                finally:
                    stop.set()
                    watcher.join()
                    for fd in foreign: native_close(fd)
                assert case == 'valid' or len(close_errors) == 2
            elif case == 'same-pipe' and owner is not None:
                # Native Darwin gives opposite ends different fstat identities.
                # Local directional shape cannot prove two independent pipes or
                # original Node custody. The Rust constructor/wiring owns that
                # proof. Demonstrate the actual feedback path before classifying.
                assert not failures and len(actual) == 2
                assert owner._pins[0][:2] != owner._pins[1][:2]
                assert owner.send(b'loop') == 4 and owner.recv(4) == b'loop'
                owner.finish()
                alias_accepted = True
            else:
                assert owner is None and failures
                assert not actual, actual
            after = live()
            leftovers = {fd: value for fd, value in after.items() if fd not in before}
            assert not leftovers, leftovers
            assert all(after.get(fd, (None,))[0] == value[0]
                       for fd, value in before.items() if fd not in released)
            return {'case': case, 'refused': bool(failures), 'failure_types': failures,
                    'alias_accepted': alias_accepted,
                    'pipe_source_identities': [before[incoming][0], before[node_write][0]],
                    'adopted': len(actual), 'leftovers': len(leftovers),
                    'originals_unchanged': True, 'signal_mask_restored': True}
        finally:
            # Any failing attempt ends this exact isolated process; do not infer
            # close authority for a reused unknown number during test teardown.
            sender.close()
            bootstrap.close()
            for fd in originals:
                if fd not in released: os.close(fd)
            os.dup2(saved, 0)
            os.close(saved)


class DataControlFoundationControls(unittest.TestCase):
    def test_actual_bootstrap_refusal_and_pipe_ownership(self):
        cases = ('valid', 'extra', 'truncated', 'later', 'missing', 'swapped',
                 'regular', 'same-pipe', 'blocking', 'prefix', 'partial',
                 'deadline', 'mark-error', 'close-errors', 'close-reuse')
        for case in cases:
            with self.subTest(case=case):
                result = subprocess.run([sys.executable, '-I', '-B', '-S', __file__, '--child', case],
                                        cwd=ROOT, capture_output=True, timeout=10)
                self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
                value = json.loads(result.stdout)
                print(json.dumps(value, sort_keys=True))
                self.assertEqual(value['leftovers'], 0)
                self.assertTrue(value['originals_unchanged'])
                self.assertTrue(value['signal_mask_restored'])


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_case(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
