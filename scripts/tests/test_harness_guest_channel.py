"""Actual original FIFO/read-close controls with small protected guest inputs."""
import copy
import io
import os
from pathlib import Path
import pickle
import stat
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_channel as channel
import harness_guest_session as session
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_guest_execution import report
from test_harness_guest_session import inputs, prepare


def send(owner, data):
    os.write(owner._fifos['inference.out'], b'RBINF1 '+str(len(data)).encode()+b'\n'+data)


def launch(reader):
    results = []
    def target():
        try:
            results.append(reader.read_request())
        except BaseException as error:
            results.append(error)
    thread = threading.Thread(target=target, name='guest-request-control')
    thread.start()
    return thread, results


class GuestChannelControls(unittest.TestCase):
    def test_ambiguous_pair_close_drains_both_and_never_retries_reused_number(self):
        with inputs() as (profile, artifacts, _):
            owner = prepare(profile, artifacts)
            reader = owner.prepare_inference_channel(4096)
            read_fd, write_fd = reader._fd, reader._write_fd
            owner._work.create_file('close-marker', b'x', maximum=1)
            marker = os.open('close-marker', os.O_RDONLY | os.O_CLOEXEC,
                             dir_fd=owner._work.fd)
            native_close = os.close
            read_error, write_error = OSError('read close uncertain'), OSError('write close uncertain')
            closed = []

            def ambiguous(handle):
                fd = handle.fileno()
                handle.close()
                self.assertTrue(handle.closed)
                closed.append(fd)
                if fd == read_fd:
                    raise read_error
                if fd == write_fd:
                    os.dup2(marker, fd)
                    raise write_error

            try:
                with patch.object(channel, '_close_copy', side_effect=ambiguous):
                    with self.assertRaises(BaseExceptionGroup) as first:
                        reader.close()
                self.assertEqual(first.exception.exceptions, (read_error, write_error))
                self.assertEqual(closed, [read_fd, write_fd])
                self.assertEqual((reader._fd, reader._write_fd), (-1, -1))
                with patch.object(channel, '_close_copy', side_effect=AssertionError('numeric close retried')):
                    with self.assertRaises(BaseExceptionGroup):
                        reader.close()
                self.assertTrue(os.path.samestat(os.fstat(write_fd), os.fstat(marker)))
                self.assertEqual(os.pread(write_fd, 1, 0), b'x')
            finally:
                native_close(write_fd)  # explicitly owned marker copy, not a retry
                native_close(marker)
                with self.assertRaises(BaseExceptionGroup):
                    owner.close()  # original outer custody still drains

    def test_recursive_read_from_cancel_callback_cannot_consume_another_frame(self):
        with inputs() as (profile, artifacts, _):
            state = {'reading': False, 'armed': False}
            def cancelled():
                if state['armed'] and not state['reading']:
                    state['reading'] = True
                    try:
                        state['nested'] = state['reader'].read_request()
                    finally:
                        state['reading'] = False
                return False
            with session.GuestSession(profile, artifacts, deadline=time.monotonic()+3,
                                      cancel=cancelled) as owner:
                reader = owner.prepare_inference_channel(4096)
                send(owner, b'first'); send(owner, b'second')
                state.update(reader=reader, armed=True)
                with self.assertRaises(store.Refused):
                    reader.read_request()
                self.assertEqual(reader.frames_read, 0)

    def test_original_private_reader_serial_frames_and_one_factory_claim(self):
        with inputs() as (profile, artifacts, _), prepare(profile, artifacts) as owner:
            for bad in (0, True, -1, store.MAX_BYTES+1):
                with self.assertRaises(store.Refused):
                    owner.prepare_inference_channel(bad)
            reader = owner.prepare_inference_channel(4096)
            fd = reader._fd
            self.assertFalse(os.get_inheritable(fd))
            self.assertFalse(os.get_blocking(fd))
            self.assertFalse(os.get_inheritable(reader._write_fd))
            self.assertFalse(os.get_blocking(reader._write_fd))
            self.assertTrue(os.path.samestat(os.fstat(reader._write_fd),
                                            os.fstat(owner._fifos['inference.in'])))
            self.assertTrue(stat.S_ISFIFO(os.fstat(fd).st_mode))
            with self.assertRaises(store.Refused):
                owner.prepare_inference_channel(4096)
            for action in (lambda: copy.copy(reader), lambda: copy.deepcopy(reader),
                           lambda: pickle.dumps(reader), lambda: reader.__init__(owner, 4096)):
                with self.assertRaises(TypeError):
                    action()
            send(owner, b'first'); send(owner, b'second')
            self.assertEqual(reader.read_request(), b'first')
            self.assertEqual(reader.read_request(), b'second')
            self.assertEqual(reader.frames_read, 2)
            self.assertEqual(repr(reader), '<GuestInferenceChannel private original FIFO owner>')
            reader.close(); reader.close()
            with self.assertRaises(OSError):
                os.fstat(fd)
            owner.check()  # only the duplicate was closed

    def test_bad_frames_and_original_deadline_poison_instead_of_resynchronizing(self):
        for invalid in (b'WRONG 1\nx', b'RBINF1 0\n', b'RBINF1 4097\n'):
            with inputs() as (profile, artifacts, _), prepare(profile, artifacts) as owner:
                reader = owner.prepare_inference_channel(4096)
                os.write(owner._fifos['inference.out'], invalid)
                with self.assertRaises(store.Refused):
                    reader.read_request()
                with self.assertRaises(store.Refused):
                    reader.read_request()
                self.assertEqual(reader.frames_read, 0)
        with inputs() as (profile, artifacts, _), prepare(profile, artifacts) as owner:
            reader = owner.prepare_inference_channel(4096)
            entered = threading.Event(); original = os.read
            os.write(owner._fifos['inference.out'], b'RBINF1 5\nab')
            now = [time.monotonic()]
            def observed(fd, count):
                data = original(fd, count)
                if fd == reader._fd and data == b'ab':
                    entered.set()
                return data
            with patch.object(os, 'read', side_effect=observed), \
                    patch.object(channel.broker.time, 'monotonic', side_effect=lambda: now[0]):
                thread, results = launch(reader)
                try:
                    self.assertTrue(entered.wait(2))
                    now[0] = owner._deadline+1
                    thread.join(timeout=2)
                    self.assertFalse(thread.is_alive())
                    self.assertIsInstance(results[0], store.Refused)
                    self.assertEqual(reader.frames_read, 0)
                finally:
                    reader.close(); thread.join()

    def test_channel_and_session_close_cancel_actual_partial_reads_before_fd_release(self):
        for closing in ('channel', 'session'):
            with inputs() as (profile, artifacts, _):
                owner = prepare(profile, artifacts)
                reader = owner.prepare_inference_channel(4096)
                fd = reader._fd
                entered = threading.Event(); original = os.read
                os.write(owner._fifos['inference.out'], b'RBINF1 5\nab')
                def observed(current, count):
                    data = original(current, count)
                    if current == fd and data == b'ab':
                        entered.set()
                    return data
                with patch.object(os, 'read', side_effect=observed):
                    thread, results = launch(reader)
                    try:
                        self.assertTrue(entered.wait(2))
                        (reader if closing == 'channel' else owner).close()
                        thread.join(timeout=2)
                        self.assertFalse(thread.is_alive())
                        self.assertIsInstance(results[0], store.Refused)
                        with self.assertRaises(OSError):
                            os.fstat(fd)
                        if closing == 'channel':
                            owner.check()
                            self.assertTrue(stat.S_ISFIFO(os.fstat(owner._fifos['inference.out']).st_mode))
                    finally:
                        owner.close(); thread.join()

    def test_same_byte_named_FIFO_replacement_refuses_without_deleting_replacement(self):
        with inputs() as (profile, artifacts, _), prepare(profile, artifacts) as owner:
            reader = owner.prepare_inference_channel(4096)
            work = owner._work
            os.rename('inference.out', 'held.out', src_dir_fd=work.fd, dst_dir_fd=work.fd)
            os.mkfifo('inference.out', 0o600, dir_fd=work.fd)
            send(owner, b'original queue')
            with self.assertRaises(store.Refused):
                reader.read_request()
            self.assertTrue(stat.S_ISFIFO(os.stat('inference.out', dir_fd=work.fd).st_mode))
            self.assertTrue(stat.S_ISFIFO(os.stat('held.out', dir_fd=work.fd).st_mode))

    def test_original_pending_VM_cleanup_still_finishes_with_input_and_channel_FDs_held(self):
        with inputs() as (profile, artifacts, _):
            owner = prepare(profile, artifacts)
            reader = owner.prepare_inference_channel(4096)
            fds = [reader._fd, reader._write_fd, owner._work.fd,
                   *owner._fifos.values(), *owner._images.pass_fds]
            class Child:
                returncode = None
                stdout, stderr = io.BytesIO(), io.BytesIO()
            child = Child(); observed = []
            def consume(original):
                try:
                    observed.append(original is child and not owner._qemu.closed
                                    and all(os.fstat(fd).st_ino > 0 for fd in fds))
                except OSError:
                    observed.append(False)
                original.returncode = -15
            with patch.object(runtime, 'kill_and_reap', side_effect=consume):
                with self.assertRaises(store.Refused):
                    with owner:
                        raise monitor.CleanupPending(child, {'outcome': 'cleanup_unknown'})
            self.assertEqual(observed, [True])
            for fd in fds:
                with self.assertRaises(OSError):
                    os.fstat(fd)

    def test_original_execution_claim_is_once_while_live_reader_uses_mutable_disk_guard(self):
        with inputs() as (profile, artifacts, _):
            owner = prepare(profile, artifacts)
            reader = owner.prepare_inference_channel(4096)
            entered, release = threading.Event(), threading.Event()
            observed, results = [], []
            def producer(qemu, images, work, port, **kwargs):
                os.pwrite(images.disk_fd, b'live guest state', 0)
                send(owner, b'query')
                observed.append(reader.read_request())
                entered.set()
                if not release.wait(2):
                    raise AssertionError('test coordinator did not release producer')
                return b'guest data', b'', report(owner)
            def execute():
                try:
                    results.append(owner.execute(12345))
                except BaseException as error:
                    results.append(error)
            with patch.object(session.vm, 'run', side_effect=producer) as run:
                thread = threading.Thread(target=execute, name='guest-execution-control')
                thread.start()
                try:
                    self.assertTrue(entered.wait(2))
                    with self.assertRaises(store.Refused):
                        owner.execute(12345)
                    with self.assertRaises(store.Refused):
                        owner.prepare_inference_channel(4096)
                    self.assertFalse(owner._closed)
                    owner.check_inference_inputs()
                    release.set(); thread.join(timeout=2)
                    self.assertFalse(thread.is_alive())
                    self.assertEqual(observed, [b'query'])
                    self.assertEqual(len(results), 1)
                    self.assertIsNone(results[0].data()['provider_usage'])
                    run.assert_called_once()
                finally:
                    release.set(); thread.join(); owner.close()

    def test_close_from_original_cancel_callback_keeps_descriptor_until_read_unwinds(self):
        with inputs() as (profile, artifacts, _):
            state = {'closing': False}
            def cancelled():
                if state['closing']:
                    state['reader'].close()
                    state['held'] = stat.S_ISFIFO(os.fstat(state['reader']._fd).st_mode)
                return False
            with session.GuestSession(profile, artifacts, deadline=time.monotonic()+3,
                                      cancel=cancelled) as owner:
                reader = owner.prepare_inference_channel(4096)
                fd = reader._fd
                state.update(reader=reader, closing=True)
                with self.assertRaises(store.Refused):
                    reader.read_request()
                self.assertTrue(state['held'])
                with self.assertRaises(OSError):
                    os.fstat(fd)


if __name__ == '__main__':
    unittest.main()
