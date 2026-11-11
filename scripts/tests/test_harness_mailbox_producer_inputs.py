"""Actual mailbox startup/work/FIFO custody; controlled file-only runtime pins."""
import copy
import errno
import fcntl
import gc
import json
import os
from pathlib import Path
import pickle
import sys
import subprocess
import weakref
import tempfile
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


def run_inputs(case):
    failures, references = [], []
    def cleanup(startup):
        try:
            startup.finish()
        except MailboxStartupCleanupPending as pending:
            assert case == 'close-fault' and pending.causes == tuple(failures)

    def inspect(startup, parent):
        references.append(weakref.ref(startup))
        baseline = live()
        with controlled(startup, parent, 'original'):
            source = sources.MailboxProfileSources.from_startup(startup)
            source.prepare_work()
            state = source._state
            before = live()
            owner = None
            native_access = None
            def close_sources():
                try:
                    source.close()
                except OSError as error:
                    assert case == 'close-fault' and error is failures[0]
            try:
                assert source.retained_producer_inputs() is None
                if case in ('open-fault', 'acquisition-interrupt'):
                    error = OSError(errno.EIO, 'controlled producer reader open refusal')
                    captured = []
                    def prepare_refused():
                        try:
                            source.prepare_producer_inputs()
                        except BaseException as actual:
                            assert actual is error
                        else:
                            raise AssertionError('failed original reader acquisition accepted')
                    if case == 'open-fault':
                        with patch.object(module.io, 'FileIO', side_effect=error):
                            prepare_refused()
                    else:
                        error = KeyboardInterrupt('controlled interruption before reader-number publication')
                        line = next(number for number, text in enumerate(
                            Path(module.__file__).read_text().splitlines(), 1)
                            if "object.__setattr__(owner, '_reader'," in text)
                        def interrupted(frame, event, _arg):
                            if frame.f_code is module._prepare.__code__ and event == 'line' and frame.f_lineno == line:
                                reader = frame.f_locals.get('reader')
                                captured.append(reader if reader is not None else frame.f_locals['owner']._file.fileno())
                                raise error
                            return interrupted
                        prior = sys.gettrace()
                        try:
                            sys.settrace(interrupted)
                            prepare_refused()
                        finally:
                            sys.settrace(prior)
                        assert len(captured) == 1
                        try:
                            os.fstat(captured[0])
                        except OSError as closed:
                            assert closed.errno == errno.EBADF
                            leaked = False
                        else:
                            leaked = True
                            os.close(captured[0])  # Recover only this control's leaked acquisition before asserting.
                        assert not leaked, 'interrupted acquisition stranded its actual native reader'

                    assert source.retained_producer_inputs() is None
                    assert state.producer.private_causes == (error,)
                    assert source.private_causes == (error,)
                    assert live() == before
                else:
                    owner = source.prepare_producer_inputs()
                    assert type(owner) is module.MailboxProducerInputs
                    assert source.retained_producer_inputs() is owner
                    assert owner.deadline == startup.deadline == state.deadline
                    owner.check_preparation()
                    assert owner._file.readable() and not owner._file.writable()
                    native_access = fcntl.fcntl(owner._reader, fcntl.F_GETFL) & os.O_ACCMODE
                    added = {fd: pin for fd, pin in live().items() if fd not in before}
                    assert set(added) == {owner._reader}
                    for operation in (module.MailboxProducerInputs, lambda:copy.copy(owner),
                                      lambda:pickle.dumps(owner), lambda:module._prepare(object())):
                        try:
                            operation()
                        except (TypeError, store.Refused):
                            pass
                        else:
                            raise AssertionError('reconstructed original producer inputs')
                    if case == 'normal':
                        reader = owner._reader
                        del owner
                        gc.collect()
                        owner = startup.retained_profile_sources().retained_producer_inputs()
                        assert owner is state.producer and owner._reader == reader
                        assert owner.is_same_inputs(source.retained_producer_inputs())
                        raw = b'untouched untrusted FIFO bytes only'
                        os.write(state.vm._fifos[1][1], raw)
                        owner.check_preparation()
                        assert os.read(owner._reader, len(raw)) == raw, 'preparation consumed request bytes'
                    elif case == 'flags':
                        os.set_inheritable(owner._reader, True)
                        try:
                            with unittest.TestCase().assertRaises(store.Refused): owner.check()
                        finally:
                            os.set_inheritable(owner._reader, False)
                        os.set_blocking(owner._reader, True)
                        try:
                            with unittest.TestCase().assertRaises(store.Refused): owner.check()
                        finally:
                            os.set_blocking(owner._reader, False)
                        owner.check_preparation()
                    elif case == 'replacement':
                        name = ROOT / state.work.relative
                        (name / 'inference.out').rename(name / 'original.in')
                        os.mkfifo(name / 'inference.out', 0o600)
                        with unittest.TestCase().assertRaises(store.Refused): owner.check()
                    elif case == 'cancel':
                        startup.close()
                        owner.check()  # Metadata remains available, no new use.
                        with unittest.TestCase().assertRaises(store.Refused): owner.check_preparation()
                    elif case == 'close-fault':
                        error = OSError(errno.EIO, 'controlled producer reader close refusal')
                        failures.append(error)
                        target, original_close = owner._reader, module._close_reader
                        with tempfile.TemporaryFile(dir=parent) as canary:
                            calls = []
                            def closed(handle):
                                fd = handle.fileno()
                                calls.append(fd)
                                original_close(handle)
                                assert fd == target
                                os.dup2(canary.fileno(), fd, inheritable=False)
                                raise error
                            with patch.object(module, '_close_reader', side_effect=closed):
                                close_sources()
                                close_sources()
                            assert calls.count(target) == 1
                            assert os.fstat(target).st_ino == os.fstat(canary.fileno()).st_ino
                            assert owner.private_causes == (error,)
                            assert source.private_causes == (error,)
                            os.close(target)  # Exactly the replacement created by this control.
                with unittest.TestCase().assertRaises(store.Refused): source.prepare_producer_inputs()
                assert not (parent / 'credentials/unopened.key').exists()
                assert not list((parent / 'provider-attempts').iterdir())
            finally:
                close_sources()
            assert state.finished and state.vm._closed
            if owner is not None:
                assert owner._closed and owner._reader == -1
                assert source.retained_producer_inputs() is owner
            assert live() == baseline
            return {'case': case, 'root_closed': True, 'no_call_or_child': True,
                    'reader_descriptor_access': native_access}
    result = run_case('full', inspect, cleanup)
    if case != 'close-fault':
        gc.collect()
        assert all(reference() is None for reference in references), 'producer retains startup cycle'
    return result


class MailboxProducerInputControls(unittest.TestCase):
    def child(self, case):
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='mailbox-producer-python-lookup-') as lookup:
            self.assertEqual(list(Path(lookup).iterdir()), [])
            result = subprocess.run([sys.executable, '-I', '-B', '-S', '-X',
                                     'pycache_prefix=' + lookup, __file__, '--child', case],
                                    cwd=ROOT, capture_output=True, timeout=15)
            self.assertEqual(list(Path(lookup).iterdir()), [])
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        self.assertEqual(result.stderr, b'')
        record = json.loads(result.stdout)
        self.assertEqual(record['leftovers'], 0)
        self.assertTrue(record['sources']['root_closed'])
        print(result.stdout.decode().strip())

    def test_original_retained_reader_does_not_consume_request(self):
        self.child('normal')

    def test_changed_reader_flags_refuse(self):
        self.child('flags')

    def test_replaced_original_fifo_refuses(self):
        self.child('replacement')

    def test_cancellation_keeps_metadata_but_refuses_current_use(self):
        self.child('cancel')

    def test_failed_open_stays_claimed_and_retains_first_error(self):
        self.child('open-fault')

    def test_close_failure_is_not_retried_on_reused_number(self):
        self.child('close-fault')

    def test_interrupted_acquisition_does_not_strand_native_reader(self):
        self.child('acquisition-interrupt')


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--child':
        print(json.dumps(run_inputs(sys.argv[2]), sort_keys=True))
    else:
        unittest.main()
