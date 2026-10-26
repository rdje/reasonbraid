"""Original small session/owned I/O with injected VM producer; no process."""
import io
from pathlib import Path
import sys
import threading
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_session as session
from harness_guest_result import GuestExecutionResult
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_guest_session import inputs, prepare


def report(owner):
    return {'scope': 'fixed-trusted-diagnostic-vm',
            'artifact_qualification_sha256': owner._images.artifact_sha256,
            'input_reverified': True, 'original_deadline_applied': True,
            'child': {'outcome': 'completed', 'child_exit': 0,
                      'direct_child_reaped': True, 'group_signals_confirmed': True,
                      'output_complete': True},
            'provider_usage': {'calls': 999}, 'outer_outcome': 'untrusted claim'}


class GuestExecutionControls(unittest.TestCase):
    def test_exact_original_producer_once_then_closed_with_untrusted_console_and_no_usage(self):
        with inputs() as (profile, artifacts, _):
            owner = prepare(profile, artifacts)
            before = owner.receipt()
            expected = owner._qemu, owner._images, owner._work, 12345
            cut = owner._deadline
            observed = []

            def producer(*args, **kwargs):
                observed.append(args)
                self.assertEqual(args, expected)
                self.assertEqual(kwargs['deadline'], cut)
                self.assertFalse(kwargs['cancel'].is_set())
                return b'guest claims completion and usage999', b'', report(owner)

            with patch.object(session.vm, 'run', side_effect=producer) as run:
                result = owner.execute(12345)
                with self.assertRaises(store.Refused):
                    owner.execute(12345)
                self.assertEqual(run.call_count, 1)
            self.assertTrue(owner._closed and owner._qemu.closed)
            data = result.data()
            self.assertEqual(data['attempt'], before['attempt'])
            self.assertEqual(data['child_exit'], 0)
            self.assertTrue(data['original_deadline_applied'])
            self.assertTrue(data['output_complete'])
            self.assertIsNone(data['provider_usage'])
            self.assertIsNone(data['outer_outcome'])
            self.assertFalse(data['launch_qualified'])
            self.assertEqual(result.stdout, b'guest claims completion and usage999')
            data['provider_usage'] = {'calls': 0}
            self.assertIsNone(result.data()['provider_usage'])
            with self.assertRaises(AttributeError):
                result._stdout = b'replacement'
            with self.assertRaises(TypeError):
                GuestExecutionResult(data)

    def test_expired_original_cut_closes_without_calling_producer_or_allowing_retry(self):
        with inputs() as (profile, artifacts, _):
            owner = prepare(profile, artifacts)
            with patch.object(session.policy.time, 'monotonic', return_value=owner._deadline+1), \
                    patch.object(session.vm, 'run') as run:
                with self.assertRaises(store.Refused):
                    owner.execute(12345)
                run.assert_not_called()
            self.assertTrue(owner._closed)
            with self.assertRaises(store.Refused):
                owner.execute(12345)

    def test_oversized_or_foreign_or_unconsumed_producer_data_refuses_and_closes(self):
        for case in ('oversize', 'foreign', 'unreaped', 'bool-exit', 'renewed-clock'):
            with self.subTest(case=case), inputs() as (profile, artifacts, _):
                owner = prepare(profile, artifacts)
                value = report(owner)
                stdout = b''
                if case == 'oversize': stdout = b'x'*(session.vm.LOG_BYTES+1)
                if case == 'foreign': value['artifact_qualification_sha256'] = 'f'*64
                if case == 'unreaped': value['child']['direct_child_reaped'] = False
                if case == 'bool-exit': value['child']['child_exit'] = True
                if case == 'renewed-clock': value['original_deadline_applied'] = False
                with patch.object(session.vm, 'run', return_value=(stdout, b'', value)):
                    with self.assertRaises(store.Refused):
                        owner.execute(12345)
                self.assertTrue(owner._closed and owner._qemu.closed)

    def test_reaped_group_uncertainty_stays_data_without_success_or_usage_authority(self):
        with inputs() as (profile, artifacts, _):
            owner = prepare(profile, artifacts)
            value = report(owner)
            value['child'].update(outcome='cleanup_unknown', group_signals_confirmed=False,
                                  output_complete=False)
            value['input_reverified'] = False
            with patch.object(session.vm, 'run', return_value=(b'', b'bounded data', value)):
                result = owner.execute(12345)
            self.assertEqual(result.data()['child_outcome'], 'cleanup_unknown')
            self.assertFalse(result.data()['group_signals_confirmed'])
            self.assertFalse(result.data()['output_complete'])
            self.assertFalse(result.data()['input_reverified'])
            self.assertIsNone(result.data()['outer_outcome'])
            self.assertIsNone(result.data()['provider_usage'])

    def test_pending_call_outside_context_still_consumes_original_cleanup_before_close(self):
        with inputs() as (profile, artifacts, _):
            owner = prepare(profile, artifacts)
            class Child:
                returncode = None
                stdout, stderr = io.BytesIO(), io.BytesIO()
            child = Child()
            pending = session.vm.monitor.CleanupPending(child, {'outcome': 'cleanup_unknown'})
            observations = []

            def consume(original):
                observations.append(original is child and not owner._images.closed
                                    and not owner._qemu.closed and owner._work.fd >= 0)
                original.returncode = -15

            with patch.object(session.vm, 'run', side_effect=pending), \
                    patch.object(runtime, 'kill_and_reap', side_effect=consume):
                with self.assertRaises(store.Refused):
                    owner.execute(12345)
            self.assertEqual(observations, [True])
            self.assertTrue(owner._closed and owner._qemu.closed)

    def test_canonical_vm_run_caps_query_and_work_at_original_cut_without_changing_default(self):
        for original in (None, 103.0):
            with self.subTest(original=original), inputs() as (profile, artifacts, _):
                with prepare(profile, artifacts) as owner:
                    calls = {}
                    signal = threading.Event()

                    def query(args, work, **kwargs):
                        calls['query'] = kwargs
                        self.assertEqual(args, ['-no-user-config', '--version'])
                        self.assertIs(work, owner._work)
                        return b'QEMU emulator version '+session.vm.QEMU_VERSION.encode()+b'\n'

                    def engine(args, work, limits, **kwargs):
                        calls['work'] = limits
                        self.assertIs(work, owner._work)
                        self.assertIs(kwargs['cancel'], signal)
                        return b'bounded', b'', report(owner)['child']

                    owner._qemu.query = query
                    with patch.object(session.vm, 'arguments', return_value=['fixed-vm']), \
                            patch.object(session.vm.time, 'monotonic', return_value=100.0), \
                            patch.object(session.vm.monitor, '_run', side_effect=engine):
                        _, _, value = session.vm.run(owner._qemu, owner._images, owner._work,
                                                     12345, cancel=signal, deadline=original)
                    self.assertEqual(calls['query']['deadline'], 105.0 if original is None else original)
                    self.assertEqual(calls['work'].deadline, 145.0 if original is None else original)
                    self.assertEqual(value['original_deadline_applied'], original is not None)


if __name__ == '__main__':
    unittest.main()
