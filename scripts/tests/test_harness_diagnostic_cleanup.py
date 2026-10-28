"""Diagnostic work-scope custody with synthetic children and real pipe readers."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_command_cleanup import child
from test_harness_runtime_dependencies import fixture


class DiagnosticCleanupControls(unittest.TestCase):
    def test_executable_query_finishes_original_cleanup_before_refusing_in_live_work(self):
        actual = child()
        try:
            with fixture() as (_, work):
                pending = runtime.PublicCommandCleanupPending(actual, work)
                executable = object.__new__(runtime.Executable)
                executable.path = Path('fixed-public-runtime')
                def consumed(owned):
                    self.assertIs(owned, actual)
                    self.assertFalse(actual.stdout.closed or actual.stderr.closed)
                    work.check()
                    owned.returncode = 0
                with patch.object(runtime.Executable, 'check'), \
                        patch.object(runtime, 'bounded_command', side_effect=pending) as command, \
                        patch.object(runtime, 'kill_and_reap', side_effect=consumed) as cleanup:
                    with self.assertRaises(store.Refused):
                        executable.query(['--fixed-query'], work, deadline=runtime.time.monotonic() + 1)
                    cleanup.assert_called_once_with(actual)
                    command.assert_called_once()
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                work.check()
        finally:
            actual.stdout.close(); actual.stderr.close()

    def test_normal_result_and_all_original_bounds_pass_through_once(self):
        with fixture() as (_, work):
            cancel = object()
            value = (b'public output', b'')
            args = ['fixed-query', '--bounded']
            with patch.object(runtime, 'bounded_command', return_value=value) as command:
                self.assertIs(runtime.diagnostic_command(args, work, deadline=42, cancel=cancel, maximum=128), value)
                command.assert_called_once_with(args, work, deadline=42, cancel=cancel, maximum=128)

    def test_repeated_unreaped_failure_and_wait_interrupt_cannot_leave_work_scope(self):
        actual = child()
        try:
            with fixture() as (_, work):
                pending = runtime.PublicCommandCleanupPending(actual, work)
                calls = []
                refused = store.Refused('synthetic still unreaped')
                interrupted = KeyboardInterrupt('synthetic cleanup interruption')
                sleeps = [KeyboardInterrupt('synthetic first sleep interruption'),
                          KeyboardInterrupt('synthetic second sleep interruption')]
                def cleanup(owned):
                    self.assertIs(owned, actual)
                    work.check()
                    self.assertFalse(actual.stdout.closed or actual.stderr.closed)
                    calls.append(owned)
                    if len(calls) == 1:
                        raise refused
                    if len(calls) == 2:
                        raise interrupted
                    owned.returncode = -9
                with patch.object(runtime, 'bounded_command', side_effect=pending) as command, \
                        patch.object(runtime, 'kill_and_reap', side_effect=cleanup), \
                        patch.object(runtime.time, 'sleep', side_effect=sleeps):
                    with self.assertRaises(BaseExceptionGroup) as caught:
                        runtime.diagnostic_command(['fixed-query'], work, deadline=42)
                    command.assert_called_once()
                self.assertEqual(len(calls), 3)
                self.assertEqual(caught.exception.exceptions, (refused, sleeps[0], interrupted, sleeps[1]))
                self.assertEqual(pending.errors, caught.exception.exceptions)
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                work.check()
        finally:
            actual.stdout.close(); actual.stderr.close()

    def test_reaped_group_uncertainty_refuses_without_second_signal_or_command(self):
        actual = child()
        try:
            with fixture() as (_, work):
                pending = runtime.PublicCommandCleanupPending(actual, work)
                def cleanup(owned):
                    work.check()
                    owned.returncode = 0
                    raise store.Refused('synthetic group confirmation failed')
                with patch.object(runtime, 'bounded_command', side_effect=pending) as command, \
                        patch.object(runtime, 'kill_and_reap', side_effect=cleanup) as reaper:
                    with self.assertRaisesRegex(store.Refused, 'group confirmation'):
                        runtime.diagnostic_command(['fixed-query'], work, deadline=42)
                    command.assert_called_once()
                    reaper.assert_called_once_with(actual)
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                work.check()
        finally:
            actual.stdout.close(); actual.stderr.close()
