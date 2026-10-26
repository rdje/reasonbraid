"""Fault injection owns real anonymous pipes but starts no actual child."""
import os
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import harness_runtime_dependencies as runtime
from test_harness_runtime_dependencies import fixture


def child():
    pipes = []
    for _ in range(2):
        reader, writer = os.pipe()
        os.close(writer)
        pipes.append(os.fdopen(reader, 'rb'))
    return SimpleNamespace(returncode=None, stdout=pipes[0], stderr=pipes[1])


class PublicCommandCleanupControls(unittest.TestCase):
    def test_unreaped_cleanup_failure_hands_off_original_child_work_and_open_pipes(self):
        actual = child()
        try:
            with fixture() as (_, work), patch.object(runtime.subprocess, 'Popen', return_value=actual), \
                    patch.object(runtime, 'kill_and_reap', side_effect=store.Refused('synthetic unreaped cleanup')):
                with self.assertRaises(runtime.PublicCommandCleanupPending) as error:
                    runtime.bounded_command(['fixed-public-query'], work, deadline=runtime.time.monotonic() + 1)
                self.assertIs(getattr(error.exception, 'child', None), actual)
                self.assertIs(error.exception.work, work)
                self.assertFalse(actual.stdout.closed)
                self.assertFalse(actual.stderr.closed)
                pending = error.exception
                with self.assertRaises(runtime.PublicCommandCleanupPending) as again:
                    pending.finish_cleanup()
                self.assertIs(again.exception, pending)
                work.check()
                def consumed(owned):
                    self.assertIs(owned, actual)
                    owned.returncode = 0
                with patch.object(runtime, 'kill_and_reap', side_effect=consumed) as cleanup:
                    pending.finish_cleanup()
                    pending.finish_cleanup()
                    cleanup.assert_called_once_with(actual)
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                work.check()
        finally:
            actual.stdout.close(); actual.stderr.close()

    def test_already_reaped_uncertainty_refuses_and_closes_without_handoff(self):
        actual = child()
        def unconfirmed(owned):
            owned.returncode = 0
            raise store.Refused('synthetic group uncertainty after reap')
        try:
            with fixture() as (_, work), patch.object(runtime.subprocess, 'Popen', return_value=actual), \
                    patch.object(runtime, 'kill_and_reap', side_effect=unconfirmed) as cleanup:
                with self.assertRaisesRegex(store.Refused, 'group uncertainty'):
                    runtime.bounded_command(['fixed-public-query'], work, deadline=runtime.time.monotonic() + 1)
                cleanup.assert_called_once_with(actual)
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
        finally:
            actual.stdout.close(); actual.stderr.close()

    def test_interrupted_unreaped_cleanup_preserves_owner_without_new_command(self):
        actual = child()
        try:
            with fixture() as (_, work), patch.object(runtime.subprocess, 'Popen', return_value=actual) as launch, \
                    patch.object(runtime, 'kill_and_reap', side_effect=KeyboardInterrupt):
                with self.assertRaises(runtime.PublicCommandCleanupPending) as error:
                    runtime.bounded_command(['fixed-public-query'], work, deadline=runtime.time.monotonic() + 1)
                pending = error.exception
                self.assertIs(pending.child, actual)
                self.assertFalse(actual.stdout.closed or actual.stderr.closed)
                launch.assert_called_once()
                def consumed(owned): owned.returncode = -9
                with patch.object(runtime, 'kill_and_reap', side_effect=consumed):
                    pending.finish_cleanup()
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                work.check()
        finally:
            actual.stdout.close(); actual.stderr.close()

    def test_external_reap_or_late_group_failure_never_retries_reused_pid(self):
        for external in (True, False):
            actual = child()
            try:
                with fixture() as (_, work):
                    pending = runtime.PublicCommandCleanupPending(actual, work)
                    if external:
                        actual.returncode = 0
                    def late_failure(owned):
                        owned.returncode = 0
                        raise store.Refused('synthetic late group uncertainty')
                    with patch.object(runtime, 'kill_and_reap', side_effect=late_failure) as cleanup:
                        with self.assertRaises(store.Refused):
                            pending.finish_cleanup()
                        with self.assertRaises(store.Refused):
                            pending.finish_cleanup()
                        self.assertEqual(cleanup.call_count, 0 if external else 1)
                    self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                    work.check()
            finally:
                actual.stdout.close(); actual.stderr.close()
