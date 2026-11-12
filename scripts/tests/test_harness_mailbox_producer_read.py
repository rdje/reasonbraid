"""First original mailbox FIFO frame and active-read outer-scope custody."""
import errno
import gc
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import harness_mailbox_producer_inputs as module
import harness_mailbox_sources as sources
import harness_private_store as store
from harness_mailbox_startup import MailboxStartupCleanupPending
from test_harness_mailbox_startup import run_case
from test_harness_mailbox_work import controlled
from test_harness_serial_startup import live


def run_read(case):
    close_errors = []
    def cleanup(startup):
        try:
            startup.finish()
        except MailboxStartupCleanupPending as pending:
            assert close_errors and pending.causes == tuple(close_errors)
        else:
            assert not close_errors

    def inspect(startup, parent):
        baseline = live()
        with controlled(startup, parent, 'original'):
            source = sources.MailboxProfileSources.from_startup(startup)
            source.prepare_work()
            state = source._state
            owner = source.prepare_producer_inputs()
            original_cut = owner.deadline
            stop, release, entered, partial = (threading.Event() for _ in range(4))
            reader = writer = None
            errors, written, result = [], [], []
            original_read = module.broker.read_frame
            held = None
            raw = json.dumps({'untrusted': startup.input.decode('utf-8')},
                             ensure_ascii=False, separators=(',', ':')).encode()
            assert len(raw) > len(startup.input)
            extra = b'RBINF1 3\nend'
            framed = b'RBINF1 ' + str(len(raw)).encode() + b'\n' + raw
            if case == 'bad-header': framed = b'RBINF1 0\n'
            if case == 'read-close-fault': framed = b'RBINF1 0\n'
            if case == 'oversize': framed = b'RBINF1 2097153\n'
            if case == 'partial': framed = b'RBINF1 999\nabc'
            if case == 'normal': framed += extra

            def write():
                try:
                    pending = memoryview(framed)
                    fd = state.vm._fifos[1][1]  # Actual guest request output, independent of reader.
                    while pending and not stop.is_set():
                        if not select.select([], [fd], [], .02)[1]: continue
                        try:
                            count = os.write(fd, pending)
                        except (BlockingIOError, InterruptedError):
                            continue
                        assert count > 0
                        pending = pending[count:]
                    written.append(not pending)
                except BaseException as error:
                    errors.append(error)

            def read():
                try:
                    result.append(owner.read_request())
                except BaseException as error:
                    errors.append(error)

            def pending_close():
                nonlocal held
                try:
                    source.close()
                except module.MailboxProducerReadPending as pending:
                    held = pending
                    assert pending.owner is owner
                else:
                    raise AssertionError('source retired an active original read')
                assert state.closed and not state.finished and not owner._finished
                assert owner._reader >= 0 and not owner._file.closed
                assert not state.vm._closed
                assert all(os.fstat(fd) for fd in held_fds)
                with unittest.TestCase().assertRaises(MailboxStartupCleanupPending): startup.finish()
                with unittest.TestCase().assertRaises(module.MailboxProducerReadPending): held.finish_cleanup()
                assert state.errors == [], 'ordinary pending state became a frozen cleanup failure'

            try:
                held_fds = tuple(live())  # All actual root/file/FIFO/import descriptors before I/O.
                assert owner.request_data is None
                if case == 'normal':
                    del owner
                    gc.collect()
                    owner = startup.retained_profile_sources().retained_producer_inputs()
                    writer = threading.Thread(target=write)
                    writer.start()
                    assert owner.read_request() == raw
                    assert owner.request_data == raw
                    writer.join(2)
                    assert not writer.is_alive() and written == [True] and not errors
                    assert os.read(owner._reader, len(extra)) == extra, 'reader consumed beyond first frame'
                    with unittest.TestCase().assertRaises(store.Refused): owner.read_request()
                    owner.check_preparation()
                elif case in ('close-active', 'same-thread-close'):
                    def paused(*args):
                        entered.set()
                        if case == 'same-thread-close':
                            pending_close()
                        else:
                            assert release.wait(2), 'control did not release actual read'
                        return original_read(*args)
                    with patch.object(module.broker, 'read_frame', side_effect=paused):
                        if case == 'same-thread-close':
                            read()
                        else:
                            reader = threading.Thread(target=read)
                            reader.start()
                            assert entered.wait(2)
                            with unittest.TestCase().assertRaises(store.Refused): owner.read_request()
                            pending_close()
                            release.set()
                            reader.join(2)
                            assert not reader.is_alive()
                    assert len(errors) == 1 and not result
                    assert owner.private_causes == source.private_causes == (errors[0],)
                    assert owner._finished and not state.finished
                    held.finish_cleanup()
                elif case == 'interrupted-claim':
                    error = KeyboardInterrupt('controlled interruption after read claim')
                    line = next(n for n, text in enumerate(Path(module.__file__).read_text().splitlines(), 1)
                                if '            self.check_preparation()' == text)
                    def interrupted(frame, event, _arg):
                        if frame.f_code is owner.read_request.__func__.__code__ and event == 'line' and frame.f_lineno == line:
                            raise error
                        return interrupted
                    prior = sys.gettrace()
                    try:
                        sys.settrace(interrupted)
                        read()
                    finally:
                        sys.settrace(prior)
                    assert errors == [error] and owner._finished and not owner._reading
                elif case == 'expired':
                    # Let the actual original cut elapse; never alter or renew it.
                    time.sleep(max(0, original_cut - time.monotonic()) + .02)
                    read()
                    assert time.monotonic() >= original_cut and len(errors) == 1
                elif case == 'cancel-before':
                    startup.close()
                    read()
                    assert len(errors) == 1
                elif case == 'cancel-after-frame':
                    def canceled_after_frame(*args):
                        data = original_read(*args)
                        assert data == raw
                        startup.close()
                        return data
                    writer = threading.Thread(target=write)
                    writer.start()
                    with patch.object(module.broker, 'read_frame', side_effect=canceled_after_frame):
                        read()
                    writer.join(2)
                    assert not writer.is_alive() and written == [True]
                    assert len(errors) == 1 and not result
                elif case == 'partial':
                    native_read = os.read
                    observed = []
                    def observe(fd, maximum):
                        data = native_read(fd, maximum)
                        if fd == owner._reader:
                            observed.append(data)
                            if b''.join(observed) == framed: partial.set()
                        return data
                    with patch.object(module.broker.os, 'read', side_effect=observe):
                        writer = threading.Thread(target=write)
                        reader = threading.Thread(target=read)
                        writer.start(); reader.start()
                        assert partial.wait(2), 'actual partial frame not consumed'
                        startup.close()
                        reader.join(2); writer.join(2)
                        assert not reader.is_alive() and not writer.is_alive()
                    assert len(errors) == 1 and written == [True] and not result
                elif case == 'read-close-fault':
                    error = OSError(errno.EIO, 'controlled read-unwind close failure')
                    close_errors.append(error)
                    native_close = module._close_reader
                    calls = []
                    def close(handle):
                        calls.append(handle.fileno())
                        native_close(handle)
                        raise error
                    writer = threading.Thread(target=write)
                    writer.start()
                    with patch.object(module, '_close_reader', side_effect=close):
                        read()
                        for _ in range(2):
                            with unittest.TestCase().assertRaises(OSError) as caught: source.close()
                            assert caught.exception is error
                    writer.join(2)
                    assert not writer.is_alive() and written == [True] and len(errors) == 1
                    assert len(calls) == 1 and isinstance(errors[0], BaseExceptionGroup)
                    primary, secondary = errors[0].exceptions
                    assert isinstance(primary, module.broker.Refused) and secondary is error
                    assert owner.private_causes == source.private_causes == (primary, error)
                else:
                    assert case in ('bad-header', 'oversize')
                    writer = threading.Thread(target=write)
                    writer.start()
                    read()
                    writer.join(2)
                    assert not writer.is_alive() and len(errors) == 1 and written == [True]
                assert owner.deadline == original_cut == startup.deadline
                if case != 'normal':
                    assert owner.request_data is None and owner._read_attempted
                    if case != 'read-close-fault':
                        assert owner.private_causes == source.private_causes == (errors[0],)
                    with unittest.TestCase().assertRaises(store.Refused): owner.read_request()
                assert not (parent / 'credentials/unopened.key').exists()
                assert not list((parent / 'provider-attempts').iterdir())
                assert not any(startup._root._claimed), 'raw DATA claimed a Call/source slot'
            finally:
                stop.set(); release.set(); startup.close()
                if reader is not None: reader.join(2)
                if writer is not None: writer.join(2)
                assert reader is None or not reader.is_alive()
                assert writer is None or not writer.is_alive()
                try:
                    source.close()
                except OSError as error:
                    assert close_errors == [error]
            assert state.finished and owner._finished and state.vm._closed
            assert live() == baseline
            assert owner.request_data == (raw if case == 'normal' else None)
            return {'case': case, 'raw_bytes': len(raw) if case == 'normal' else 0,
                    'reader_joined': True, 'writer_joined': True, 'outer_closed': True,
                    'raw_data_only': True}
    return run_case('full', inspect, cleanup)


class MailboxProducerReadControls(unittest.TestCase):
    def child(self, case):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-read-python-lookup-') as lookup:
            self.assertEqual(list(Path(lookup).iterdir()), [])
            result = subprocess.run([sys.executable, '-I', '-B', '-S', '-X',
                                     'pycache_prefix=' + lookup, __file__, '--child', case],
                                    cwd=ROOT, capture_output=True, timeout=15)
            self.assertEqual(list(Path(lookup).iterdir()), [])
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        self.assertEqual(result.stderr, b'')
        record = json.loads(result.stdout)
        self.assertEqual(record['leftovers'], 0)
        self.assertTrue(record['sources']['outer_closed'])
        print(result.stdout.decode().strip())

    def test_actual_full_input_first_frame_and_alias_loss(self): self.child('normal')
    def test_close_keeps_all_outer_fds_until_active_read_returns(self): self.child('close-active')
    def test_same_read_thread_close_stays_pending_without_deadlock(self): self.child('same-thread-close')
    def test_interrupted_claim_retires_after_actual_scope_unwind(self): self.child('interrupted-claim')
    def test_partial_frame_cancel_publishes_no_data(self): self.child('partial')
    def test_actual_original_cut_expiry_stays_spent(self): self.child('expired')
    def test_cancel_before_read_stays_spent(self): self.child('cancel-before')
    def test_final_current_guard_refuses_completed_frame_after_cancel(self): self.child('cancel-after-frame')
    def test_zero_length_header_refuses(self): self.child('bad-header')
    def test_oversize_header_refuses_before_body_read(self): self.child('oversize')
    def test_read_and_close_failures_preserve_first_cause_without_retry(self): self.child('read-close-fault')


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_read(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
