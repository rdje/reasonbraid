"""Focused actual launcher custody, with explicitly labeled cleanup faults."""
import array
from contextlib import contextmanager
import errno
import fcntl
import json
import os
from pathlib import Path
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
import harness_private_store as store
import harness_raw_read_attempt as attempt
import harness_raw_read_protocol as wire
from project_env import local_directory


def causes(error, seen=None):
    seen = set() if seen is None else seen
    if id(error) in seen:
        return []
    seen.add(id(error))
    values = [error]
    children = error.exceptions if isinstance(error, BaseExceptionGroup) else ()
    for value in (*children, error.__cause__, error.__context__):
        if value is not None:
            values.extend(causes(value, seen))
    return values


class AttemptTests(unittest.TestCase):
    @contextmanager
    def fixture(self, *, blocking=True):
        base = local_directory(ROOT, 'target/harness-raw-attempt-tests')
        evidence = Path(tempfile.mkdtemp(prefix='attempt-', dir=base))
        reader, peer = socket.socketpair()
        reader.setblocking(blocking)
        reader.set_inheritable(True)  # Only the new borrow is changed.
        borrow = attempt.RawReadBorrow(reader)
        original, children, launches = subprocess.Popen, [], []

        def launch(**kwargs):
            self.assertEqual(kwargs['args'][1:4], ['-I', '-B', '-S'])
            self.assertEqual(Path(kwargs['args'][4]), ROOT/'scripts'/attempt.SCRIPT)
            self.assertEqual(len(kwargs['args']), 5)
            self.assertEqual(kwargs['stdin'], borrow.fd)
            self.assertTrue(kwargs['close_fds'])
            self.assertTrue(kwargs['start_new_session'])
            self.assertEqual(set(kwargs['env']), {'PATH', 'LANG', 'HOME', 'TMPDIR'})
            work = kwargs['cwd']
            self.assertTrue(work.is_relative_to(ROOT))
            self.assertEqual(kwargs['env']['HOME'], str(work))
            self.assertEqual(kwargs['env']['TMPDIR'], str(work))
            owner = borrow._active
            for fd in (owner.source, owner.program.fd, owner.work.fd,
                       owner.root.fd, owner.scripts.fd):
                os.fstat(fd)
            self.assertEqual(owner.builder, kwargs)
            for role in ('stdin', 'stdout', 'stderr'):
                self.assertFalse(os.get_inheritable(kwargs[role]))
            self.assertTrue(stat.S_ISFIFO(os.fstat(kwargs['stdout']).st_mode))
            self.assertTrue(stat.S_ISFIFO(os.fstat(kwargs['stderr']).st_mode))
            self.assertEqual(fcntl.fcntl(kwargs['stdout'], fcntl.F_GETFL)&os.O_ACCMODE, os.O_WRONLY)
            self.assertEqual(fcntl.fcntl(kwargs['stderr'], fcntl.F_GETFL)&os.O_ACCMODE, os.O_RDONLY)
            child = original(**kwargs)
            children.append(child)
            launches.append({'pid': child.pid, 'work': work.relative_to(ROOT).as_posix(),
                             'fixed_stdio': True, 'held_before_spawn': True})
            return child

        try:
            with patch.object(attempt.subprocess, 'Popen', launch):
                yield borrow, reader, peer, children
        finally:
            # This is test-owned recovery only; never abandon a real helper on
            # an assertion failure. No poll or signal after actual consumption.
            owner = borrow._active
            if owner is not None:
                owner.pending.finish_cleanup()
            borrow.close()
            reader.close()
            peer.close()
            self.assertTrue(all(child.returncode is not None for child in children))
            for row, child in zip(launches, children):
                row['returncode'] = child.returncode
            (evidence/'facts.json').write_text(json.dumps(launches)+'\n')
            print(json.dumps({'evidence': evidence.relative_to(ROOT).as_posix(),
                              'children_consumed': len(children)}))

    def test_exact_next_bytes_eof_and_original_flags(self):
        for blocking in (True, False):
            with self.fixture(blocking=blocking) as (borrow, reader, peer, children):
                initial = fcntl.fcntl(reader.fileno(), fcntl.F_GETFL)
                peer.sendall(b'DATANEXT')
                result = borrow.read(4, 4, deadline=time.monotonic()+3)
                self.assertEqual((result.status, result.data), (wire.DATA, b'DATA'))
                self.assertIsNotNone(children[-1].returncode)
                self.assertEqual(fcntl.fcntl(reader.fileno(), fcntl.F_GETFL), initial)
                self.assertTrue(reader.get_inheritable())
                self.assertFalse(os.get_inheritable(borrow.fd))
                # Closing the writer's Python object cannot release the reader
                # borrow. The peer also exits after queueing the next extent.
                reader.close()
                peer.close()
                result = borrow.read(8, 8, deadline=time.monotonic()+3)
                self.assertEqual((result.status, result.data), (wire.EOF, b'NEXT'))
                self.assertEqual(fcntl.fcntl(borrow.fd, fcntl.F_GETFL), initial)
                self.assertEqual(len(children), 2)

    def test_actual_rights_refuse_after_consumption_and_restore_mode(self):
        with self.fixture() as (borrow, reader, peer, children):
            initial = fcntl.fcntl(reader.fileno(), fcntl.F_GETFL)
            with (ROOT/'Cargo.toml').open('rb') as known:
                before = os.fstat(known.fileno())
                peer.sendmsg([b'DATA'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                         array.array('i', [known.fileno()]))])
                with self.assertRaises(attempt.RawReadFailure) as raised:
                    borrow.read(4, 4, deadline=time.monotonic()+3)
                failure = raised.exception
                self.assertEqual(failure.status, wire.REFUSED)
                self.assertTrue(failure.complete)
                self.assertTrue(any('ancillary' in value[2] for value in failure.records))
                self.assertEqual(os.fstat(known.fileno()), before)
            self.assertEqual(children[-1].returncode, 0)
            self.assertIsNone(borrow._active)
            self.assertEqual(fcntl.fcntl(reader.fileno(), fcntl.F_GETFL), initial)

    def test_launch_failure_and_closed_or_busy_borrow(self):
        with self.fixture() as (borrow, reader, peer, children):
            failed = OSError(errno.EAGAIN, 'labeled launch refusal')
            with patch.object(attempt.subprocess, 'Popen', side_effect=failed):
                with self.assertRaises(OSError) as raised:
                    borrow.read(1, 1, deadline=time.monotonic()+3)
            self.assertIs(raised.exception, failed)
            self.assertIsNone(borrow._active)
            self.assertFalse(children)
            self.assertTrue(os.get_blocking(reader.fileno()))
            borrow.close()
            with self.assertRaises(store.Refused):
                borrow.read(1, 1, deadline=time.monotonic()+1)
            self.assertIsNone(borrow._active)

    def test_pending_original_child_resources_and_retry_first_causes(self):
        with self.fixture() as (borrow, reader, peer, children):
            original_cleanup = attempt.kill_and_reap
            interruption = InterruptedError(errno.EINTR, 'labeled first cleanup interruption')
            with patch.object(attempt, 'kill_and_reap', side_effect=interruption):
                with self.assertRaises(attempt.RawReadCleanupPending) as raised:
                    borrow.read(1, 1, deadline=time.monotonic()+.5)
            pending = raised.exception
            self.assertIs(pending.child, children[0])
            self.assertIsNone(pending.child.returncode)
            self.assertIn(interruption, pending.errors)
            self.assertTrue(any('deadline' in str(error) for error in pending.errors))
            owner = pending.attempt
            for fd in (owner.source, owner.program.fd, owner.work.fd,
                       owner.root.fd, owner.scripts.fd, borrow.fd, *owner.pipes.values()):
                os.fstat(fd)
            self.assertFalse(os.get_blocking(borrow.fd))
            with self.assertRaises(attempt.RawReadCleanupPending) as close:
                borrow.close()
            self.assertIs(close.exception, pending)
            with self.assertRaises(store.Refused):
                borrow.read(1, 1, deadline=time.monotonic()+1)
            self.assertEqual(len(children), 1)
            events = []

            def consume(child):
                self.assertIs(child, pending.child)
                self.assertFalse(os.get_blocking(borrow.fd))
                events.append('before_actual_wait')
                original_cleanup(child)
                self.assertIsNotNone(child.returncode)
                events.append('after_actual_wait')

            with patch.object(attempt, 'kill_and_reap', consume):
                pending.finish_cleanup()
                pending.finish_cleanup()  # No repeated signal/wait after reap.
            self.assertEqual(events, ['before_actual_wait', 'after_actual_wait'])
            self.assertTrue(owner.done)
            self.assertIsNone(borrow._active)
            self.assertTrue(os.get_blocking(reader.fileno()))
            self.assertIn(interruption, pending.errors)
            self.assertLess(owner.source, 0)
            self.assertFalse(owner.pipes)

    def test_cancellation_consumes_original_helper(self):
        with self.fixture() as (borrow, reader, peer, children):
            cancel = threading.Event()
            setter = threading.Thread(target=lambda: (time.sleep(.15), cancel.set()))
            setter.start()
            try:
                with self.assertRaises(BaseException) as raised:
                    borrow.read(1, 1, deadline=time.monotonic()+3, cancel=cancel)
            finally:
                setter.join()
            self.assertTrue(any('cancelled' in str(value) for value in causes(raised.exception)))
            self.assertIsNotNone(children[0].returncode)
            self.assertTrue(os.get_blocking(reader.fileno()))

    def test_reader_borrow_survives_writer_close_and_requires_join(self):
        with self.fixture() as (borrow, reader, peer, children):
            collecting = threading.Event()
            result, failures = [], []
            original = attempt._Attempt._collect

            def collect(owner):
                collecting.set()
                return original(owner)

            def read():
                try:
                    result.append(borrow.read(4, 4, deadline=time.monotonic()+3))
                except BaseException as error:
                    failures.append(error)

            with patch.object(attempt._Attempt, '_collect', collect):
                worker = threading.Thread(target=read)
                worker.start()
                try:
                    self.assertTrue(collecting.wait(2))
                    with self.assertRaises(attempt.RawReadCleanupPending) as raised:
                        borrow.close()
                    with self.assertRaisesRegex(store.Refused, 'join'):
                        raised.exception.finish_cleanup()
                    self.assertIsNone(children[0].returncode)
                    reader.close()
                    peer.sendall(b'DATA')
                finally:
                    peer.close()
                    worker.join(4)
            self.assertFalse(worker.is_alive())
            self.assertFalse(failures)
            self.assertEqual([(value.status, value.data) for value in result], [(wire.DATA, b'DATA')])
            self.assertEqual(children[0].returncode, 0)
            self.assertTrue(os.get_blocking(borrow.fd))

    def test_mode_restore_failure_retains_reaped_owner_without_rewait(self):
        with self.fixture() as (borrow, reader, peer, children):
            peer.sendall(b'DATA')
            native = fcntl.fcntl
            error = OSError(errno.EIO, 'labeled post-restoration failure')

            def restore(fd, operation, *args):
                result = native(fd, operation, *args)
                if fd == borrow.fd and operation == fcntl.F_SETFL:
                    self.assertIsNotNone(children[0].returncode)
                    raise error
                return result

            with patch.object(attempt.fcntl, 'fcntl', restore):
                with self.assertRaises(attempt.RawReadCleanupPending) as raised:
                    borrow.read(4, 4, deadline=time.monotonic()+3)
            pending = raised.exception
            self.assertIs(pending.child, children[0])
            self.assertEqual(pending.child.returncode, 0)
            self.assertIn(error, pending.errors)
            self.assertTrue(pending.attempt.consumed)
            os.fstat(pending.attempt.source)
            with patch.object(attempt, 'kill_and_reap') as reaper, \
                    patch.object(pending.child, 'wait') as wait:
                pending.finish_cleanup()
                pending.finish_cleanup()
            reaper.assert_not_called()
            wait.assert_not_called()
            self.assertIsNone(borrow._active)
            self.assertTrue(os.get_blocking(reader.fileno()))

    def test_lost_wait_reaped_uncertainty_and_ambiguous_close_never_retry(self):
        # Each test-only parent exits with intentionally retained uncertain
        # resources. Its exact helper has already been consumed by native wait;
        # process exit is test cleanup, never a production cleanup receipt.
        driver = r'''
import errno,json,os,socket,sys,time
sys.path.insert(0,ROOT+'/scripts')
import harness_raw_read_attempt as attempt
reader,peer=socket.socketpair();borrow=attempt.RawReadBorrow(reader)
native_cleanup=attempt.kill_and_reap;native_close=os.close
native_collect=attempt._Attempt._collect;closing=None
calls=[];closed=[];native_status=None
def collect(owner):
    global closing
    closing=owner.pipes['request_write']
    return native_collect(owner)
def cleanup(child):
    global native_status
    calls.append(child.pid)
    if CASE=='lost':
        native_status=os.waitpid(child.pid,0)
        return native_cleanup(child)  # Actual ECHILD with stale Popen custody.
    native_cleanup(child)
    native_status=(child.pid,child.returncode)
    if CASE=='reaped': raise OSError(errno.EIO,'labeled post-reap uncertainty')
def close(fd):
    native_close(fd)
    if CASE=='close' and fd==closing:
        closed.append(fd)
        raise OSError(errno.EIO,'labeled post-close uncertainty')
attempt.kill_and_reap=cleanup
if CASE=='close':
    attempt.os.close=close
    attempt._Attempt._collect=collect
try:
    borrow.read(1,1,deadline=time.monotonic()+.25)
except attempt.RawReadCleanupPending as pending:
    initial=pending.errors
    for _ in range(2):
        try: pending.finish_cleanup()
        except attempt.RawReadCleanupPending as again: assert again is pending
        else: raise AssertionError('uncertain cleanup became success')
    assert len(calls)==1,(CASE,calls)
    assert native_status[0]==pending.child.pid
    assert (pending.child.returncode is None)==(CASE=='lost')
    assert initial==pending.errors
    assert len(closed)==(1 if CASE=='close' else 0)
    os.fstat(pending.attempt.source);os.fstat(borrow.fd)
    assert not pending.attempt.done
    print(json.dumps({'case':CASE,'exact_helper_consumed_by_probe':True,
          'cleanup_calls':len(calls),'close_attempts':len(closed),
          'pending_retained':True,'errors':[(type(e).__name__,str(e)) for e in pending.errors]}),flush=True)
    os._exit(0)  # No destructor may poll the deliberately lost wait owner.
raise AssertionError('pending owner required')
'''
        base = local_directory(ROOT, 'target/harness-raw-attempt-tests')
        evidence = Path(tempfile.mkdtemp(prefix='uncertain-', dir=base))
        for case in ('lost', 'reaped', 'close'):
            code = 'ROOT='+repr(str(ROOT))+'\nCASE='+repr(case)+'\n'+driver
            run = subprocess.run([sys.executable, '-I', '-B', '-S', '-c', code],
                                 cwd=evidence, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=8)
            (evidence/(case+'.stdout')).write_bytes(run.stdout)
            (evidence/(case+'.stderr')).write_bytes(run.stderr)
            self.assertEqual(run.returncode, 0, run.stderr.decode())
            result = json.loads(run.stdout)
            self.assertTrue(result['pending_retained'])
            self.assertEqual(result['cleanup_calls'], 1)
            print(json.dumps(result))
        print(json.dumps({'evidence': evidence.relative_to(ROOT).as_posix()}))

    def test_original_cut_after_actual_wait(self):
        original_wait = attempt._Attempt._wait
        with self.fixture() as (borrow, reader, peer, children):
            peer.sendall(b'DATA')
            waited = []

            def late(owner):
                original_wait(owner)
                self.assertTrue(owner.consumed)
                waited.append(owner.child.returncode)
                time.sleep(max(0, owner.deadline-time.monotonic())+.01)

            with patch.object(attempt._Attempt, '_wait', late):
                with self.assertRaises(store.Refused) as raised:
                    borrow.read(4, 4, deadline=time.monotonic()+.8)
            self.assertIn('deadline', str(raised.exception))
            self.assertEqual(waited, [0])
            self.assertIsNone(borrow._active)
            self.assertTrue(os.get_blocking(reader.fileno()))


if __name__ == '__main__':
    unittest.main()
