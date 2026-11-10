"""Actual isolated rights ownership for harness_mailbox_source_startup.py."""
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
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
sys.path.insert(0, str(ROOT/'scripts/tests'))
import harness_data_control as control
import harness_mailbox_source_startup as module
import harness_private_store as store
from harness_serial_startup import SerialStartup
from test_harness_data_control import live, exec_has


def causes(error):
    if isinstance(error, BaseExceptionGroup):
        return [item for nested in error.exceptions for item in causes(nested)]
    return [error]


def run_case(case):
    resource.setrlimit(resource.RLIMIT_NOFILE, (256, 256))
    saved = os.dup(0)
    sender, bootstrap = socket.socketpair()
    incoming, node_write = os.pipe()
    node_read, outgoing = os.pipe()
    header, header_write = os.pipe()
    originals = (incoming, node_write, node_read, outgoing, header, header_write)
    for fd in originals[:4]:
        os.set_blocking(fd, False)
    expected = b'header = "Authorization: Bearer '+b'A'*512+b'"\n'
    os.write(header_write, expected)
    owner, failures, released = None, [], set()
    native_close = os.close
    with tempfile.TemporaryFile(dir=ROOT/'target') as canary:
        try:
            os.dup2(bootstrap.fileno(), 0, inheritable=True)
            before = live()
            rights, body = [incoming, outgoing, header], module.BOOTSTRAP
            if case == 'extra': rights.append(header)
            elif case == 'truncated': rights *= 32
            elif case == 'missing': rights = []
            elif case == 'swapped': rights[0], rights[1] = rights[1], rights[0]
            elif case == 'key-write': rights[2] = header_write
            elif case == 'key-regular': rights[2] = canary.fileno()
            elif case == 'key-alias': rights[2] = incoming
            elif case == 'same-pipe': rights[2] = node_read
            elif case == 'blocking-control': os.set_blocking(incoming, True)
            elif case == 'prefix': body = b'!'+body[1:]
            elif case in ('partial', 'deadline'): body = body[:1]
            elif case == 'trailing': body += b'!'
            elif case == 'nonblocking-key': os.set_blocking(header, False)
            first = body[:1] if case == 'later' else body
            sender.sendmsg([first], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                     array.array('i', rights))] if rights else [])
            if case == 'later':
                sender.sendmsg([body[1:]], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                           array.array('i', rights*32))])
            if case != 'deadline': sender.shutdown(socket.SHUT_WR)
            mask = signal.pthread_sigmask(signal.SIG_BLOCK, set())
            native_mark, native_mask = os.set_inheritable, signal.pthread_sigmask
            def mark(fd, flag):
                native_mark(fd, flag)
                if case == 'mark-error' and fd not in before:
                    raise KeyboardInterrupt('controlled actual import mark interruption')
            def restore(how, values):
                result = native_mask(how, values)
                if case == 'restore-error' and how == signal.SIG_SETMASK and values == mask:
                    raise KeyboardInterrupt('controlled restored mask interruption')
                return result
            check = module.MailboxSourceStartup.check
            def checked(actual):
                check(actual)
                if case == 'adoption-error':
                    raise KeyboardInterrupt('controlled post-transfer interruption')
            started = time.monotonic()
            with patch.object(os, 'set_inheritable', side_effect=mark), \
                    patch.object(signal, 'pthread_sigmask', side_effect=restore), \
                    patch.object(module.MailboxSourceStartup, 'check', checked):
                try:
                    owner = module.MailboxSourceStartup.from_stdio()
                except BaseException as error:
                    failures.extend(type(item).__name__ for item in causes(error))
            elapsed = time.monotonic()-started
            if case == 'deadline': assert 5 <= elapsed < 8, elapsed
            assert signal.pthread_sigmask(signal.SIG_BLOCK, set()) == mask
            after_adoption = live()
            actual = {fd: value for fd, value in after_adoption.items() if fd not in before}
            assert all(after_adoption.get(fd, (None,))[0] == value[0]
                       for fd, value in before.items()), 'original descriptor changed'
            assert not os.get_inheritable(0)
            for factory in (module.MailboxSourceStartup.from_stdio,
                            control.FixedDataControl.from_stdio, SerialStartup.from_stdio):
                try: factory()
                except store.Refused: pass
                else: raise AssertionError('bootstrap retry through another family')
            alias_accepted = False
            positive = case in ('valid', 'nonblocking-key', 'close-errors', 'close-reuse')
            if positive:
                assert not failures and owner is not None, failures
                assert len(actual) == 3 and started <= owner.startup_started <= started+elapsed
                owner.check()
                assert all(not value[1] and not exec_has(fd) for fd, value in actual.items())
                assert not os.get_blocking(owner._header)
                for operation in (module.MailboxSourceStartup, lambda: copy.copy(owner)):
                    try: operation()
                    except TypeError: pass
                    else: raise AssertionError('recreated bootstrap owner')
                native_close(header_write); released.add(header_write)
                # Factory read no material: all exact header bytes remain here.
                assert os.read(owner._header, 1024) == expected
                assert os.read(owner._header, 1) == b''
                channel = owner.control
                os.write(node_write, b'original input')
                assert channel.recv(14) == b'original input'
                assert channel.send(b'original output') == 15
                assert os.read(node_read, 15) == b'original output'
                native_close(outgoing); released.add(outgoing)
                read_fd, write_fd, header_fd = channel.fileno(), channel.write_fileno(), owner._header
                joined, entered, watcher_errors = threading.Event(), threading.Event(), []
                def watch():
                    try:
                        with selectors.DefaultSelector() as selector:
                            selector.register(read_fd, selectors.EVENT_READ)
                            selector.register(header_fd, selectors.EVENT_READ)
                            entered.set()
                            assert joined.wait(2)
                            assert os.fstat(read_fd) and os.fstat(header_fd)
                    except BaseException as error:
                        watcher_errors.append(error)
                watcher = threading.Thread(target=watch)
                watcher.start()
                assert entered.wait(2)
                close_errors, foreign = [], []
                def close(fd):
                    native_close(fd)
                    if fd in (read_fd, write_fd, header_fd):
                        error = OSError(errno.EIO, 'controlled released close failure')
                        close_errors.append(error)
                        if case == 'close-reuse' and fd == header_fd:
                            os.dup2(canary.fileno(), fd, inheritable=False)
                            foreign.append(fd)
                        raise error
                try:
                    with patch.object(os, 'close', side_effect=close if case.startswith('close-') else native_close):
                        try: owner.close()
                        except OSError as error: assert error is close_errors[0]
                        assert os.read(node_read, 1) == b''
                        assert os.fstat(read_fd) and os.fstat(header_fd)
                        try: owner.check()
                        except store.Refused: pass
                        else: raise AssertionError('current use after close')
                        joined.set(); watcher.join()
                        assert not watcher_errors, watcher_errors
                        for operation in (owner.finish, owner.finish, owner.close):
                            try: operation()
                            except BaseException as error:
                                assert set(causes(error)) == set(close_errors)
                        if foreign:
                            assert os.path.samestat(os.fstat(foreign[0]), os.fstat(canary.fileno()))
                finally:
                    joined.set(); watcher.join()
                    for fd in foreign: native_close(fd)
                assert len(close_errors) == (3 if case.startswith('close-') else 0)
            elif case == 'same-pipe' and owner is not None:
                # Known Darwin limitation: opposite pipe ends have distinct
                # pins. Demonstrate the actual feedback path; only the original
                # Rust launcher can supply independent-pair/key provenance.
                assert not failures and len(actual) == 3
                assert owner.control.send(b'feedback') == 8
                assert os.read(owner._header, 8) == b'feedback'
                owner.finish()
                alias_accepted = True
            else:
                assert owner is None and failures and not actual, (case, failures, actual)
            after = live()
            assert not {fd for fd in after if fd not in before}, 'unconsumed import'
            assert all(after.get(fd, (None,))[0] == value[0]
                       for fd, value in before.items() if fd not in released)
            return {'case': case, 'adopted': len(actual), 'refused': bool(failures),
                    'failure_types': failures, 'leftovers': 0, 'originals_unchanged': True,
                    'signal_mask_restored': True, 'alias_accepted': alias_accepted,
                    'elapsed_seconds': elapsed}
        finally:
            sender.close(); bootstrap.close()
            for fd in originals:
                if fd not in released: native_close(fd)
            os.dup2(saved, 0); native_close(saved)


class MailboxSourceStartupControls(unittest.TestCase):
    def test_actual_three_role_bootstrap_and_joined_cleanup(self):
        cases = ('valid', 'nonblocking-key', 'extra', 'truncated', 'later', 'missing',
                 'swapped', 'key-write', 'key-regular', 'key-alias', 'same-pipe', 'blocking-control',
                 'prefix', 'partial', 'trailing', 'deadline', 'mark-error', 'adoption-error',
                 'restore-error', 'close-errors', 'close-reuse')
        for case in cases:
            with self.subTest(case=case), \
                    tempfile.TemporaryDirectory(prefix='mailbox-source-cache-', dir=ROOT/'target') as cache:
                # -I ignores ambient cache settings; -B alone permits stale reads.
                result = subprocess.run([sys.executable, '-X', 'pycache_prefix='+cache,
                    '-I', '-B', '-S', __file__, '--child', case], cwd=ROOT,
                    capture_output=True, timeout=12)
                self.assertEqual(result.returncode, 0, (case, result.stdout, result.stderr))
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
