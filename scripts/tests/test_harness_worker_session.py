"""Actual protected fixture sources; runtime/child evidence is synthetic."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as transport
import harness_runtime_dependencies as dependencies
import harness_worker_session as worker
from harness_provider_credentials import ValidatedRequest
from test_harness_command_cleanup import child
from test_harness_provider_credentials import KEY, key_fixture, frame
from test_harness_provider_fixture import CA, PublicTool


class PublicPython:
    instances = []
    def __init__(self, work, **kwargs):
        self.work = work; self.arguments = kwargs; self.closed = False
        self.instances.append(self)
    def check(self):
        if self.closed: raise store.Refused('closed synthetic interpreter')
    def close(self): self.closed = True
    def __enter__(self): return self
    def __exit__(self, *args): self.close()


@contextmanager
def sources():
    with key_fixture() as (_, profile, _), profile.attempts.walk('worker', create=True, private=True) as work:
        request = ValidatedRequest(profile, frame(profile))
        work.create_file('request.json', request.encoded, maximum=2*1024*1024)
        work.create_file('certificate.pem', CA)
        with patch.object(worker, 'WorkerPythonRuntime', PublicPython), \
                patch.object(transport, 'Executable', PublicTool), \
                patch.object(transport, 'qualify_runtime', return_value={'synthetic': True}) as query:
            yield profile, work, query


def session(profile, work, **kwargs):
    return worker.FixtureWorkerSession(profile.relative, work.relative, 12345,
        deadline=kwargs.get('deadline', time.monotonic()+5), cancel=kwargs.get('cancel'))


class WorkerSessionControls(unittest.TestCase):
    def test_original_protected_call_is_unused_and_all_session_fds_close(self):
        with sources() as (profile, work, query), patch.object(monitor, '_run') as run:
            with session(profile, work) as owned:
                self.assertIs(owned.call._request, owned.request)
                self.assertIs(owned.lease.profile, owned.profile)
                self.assertIs(owned.source.lease, owned.lease)
                self.assertFalse(owned.call.used)
                self.assertNotIn(KEY, repr(owned))
                self.assertEqual(query.call_args.kwargs['deadline'], owned.deadline)
                self.assertIs(query.call_args.kwargs['cancel'], owned.cancel)
                fds = [owned.profile.fd, owned.work.fd, owned.body.fd, owned.ca.fd, owned.lease.fd, owned.source.fd]
                python = owned.python
            self.assertTrue(python.closed)
            for fd in fds:
                with self.assertRaises(OSError): os.fstat(fd)
            with self.assertRaises(store.Refused): owned.check()
            run.assert_not_called()
            profile.check(); work.check()

    def test_outside_attempts_wrong_endpoint_and_bad_canonical_inputs_refuse(self):
        for case in ('outside', 'endpoint', 'body', 'certificate', 'missing'):
            with self.subTest(case=case), sources() as (profile, work, _), \
                    patch.object(worker, 'WorkerPythonRuntime') as python, patch.object(worker, 'CredentialLease') as lease:
                selected = work
                if case == 'outside': selected = profile.directory
                elif case == 'endpoint':
                    value = json.loads(profile.directory.read_file(profile.name))
                    value['endpoint'] = 'https://api.example.com/v1/responses'
                    fd = os.open(profile.name, os.O_WRONLY | os.O_TRUNC, dir_fd=profile.directory.fd)
                    try: os.write(fd, json.dumps(value).encode())
                    finally: os.close(fd)
                elif case == 'missing': os.unlink('request.json', dir_fd=work.fd)
                else:
                    name = 'request.json' if case == 'body' else 'certificate.pem'
                    fd = os.open(name, os.O_WRONLY | os.O_TRUNC, dir_fd=work.fd)
                    try: os.write(fd, b'not canonical or qualified')
                    finally: os.close(fd)
                with self.assertRaisesRegex(store.Refused, '^protected worker inputs refused$'):
                    session(profile, selected)
                python.assert_not_called(); lease.assert_not_called()

    def test_reflected_key_refuses_without_dispatch_or_new_files(self):
        with sources() as (profile, work, _), patch.object(monitor, '_run') as run:
            request = ValidatedRequest(profile, frame(profile, KEY))
            fd = os.open('request.json', os.O_WRONLY | os.O_TRUNC, dir_fd=work.fd)
            try: os.write(fd, request.encoded)
            finally: os.close(fd)
            before = sorted(os.listdir(work.fd))
            with self.assertRaises(store.Refused): session(profile, work)
            self.assertEqual(sorted(os.listdir(work.fd)), before)
            self.assertTrue(PublicPython.instances[-1].closed)
            run.assert_not_called()

    def test_pre_and_post_preparation_cancellation_preserve_outer_sources(self):
        with sources() as (profile, work, _):
            cancel = threading.Event(); cancel.set()
            with patch.object(worker, 'WorkerPythonRuntime') as python:
                with self.assertRaises(store.Refused): session(profile, work, cancel=cancel)
                python.assert_not_called()
            cancel.clear()
            with session(profile, work, cancel=cancel) as owned:
                cancel.set()
                with self.assertRaises(store.Refused): owned.check()
            profile.check(); work.check()

    def test_pending_runtime_cleanup_keeps_original_work_until_consumed(self):
        actual = child()
        try:
            with sources() as (profile, work, _):
                pending = monitor.CleanupPending(actual, {'outcome': 'cleanup_unknown'})
                def consumed(owned):
                    self.assertIs(owned, actual)
                    runtime = PublicPython.instances[-1]
                    self.assertFalse(runtime.closed); runtime.work.check()
                    owned.returncode = -9
                with patch.object(transport, 'qualify_runtime', side_effect=pending), \
                        patch.object(dependencies, 'kill_and_reap', side_effect=consumed) as cleanup, \
                        patch.object(worker, 'CredentialLease') as lease:
                    with self.assertRaisesRegex(store.Refused, 'preparation had uncertain cleanup'):
                        session(profile, work)
                    cleanup.assert_called_once_with(actual); lease.assert_not_called()
                self.assertTrue(PublicPython.instances[-1].closed)
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                profile.check(); work.check()
        finally:
            actual.stdout.close(); actual.stderr.close()

    def test_pending_transport_cleanup_keeps_lease_and_inputs_until_consumed(self):
        actual = child()
        try:
            with sources() as (profile, work, _):
                pending = monitor.CleanupPending(actual, {'outcome': 'cleanup_unknown'})
                def consumed(process):
                    self.assertIs(process, actual)
                    owned.lease.check(); owned.body.check(); owned.ca.check()
                    self.assertFalse(owned.python.closed)
                    process.returncode = -9
                with patch.object(monitor, '_run', side_effect=pending), \
                        patch.object(dependencies, 'kill_and_reap', side_effect=consumed):
                    with self.assertRaisesRegex(store.Refused, 'transport had uncertain cleanup'):
                        with session(profile, work) as owned:
                            original = owned.call
                            original.dispatch_completed()
                self.assertTrue(original.used)
                self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                with self.assertRaises(store.Refused): owned.lease.check()
                profile.check(); work.check()
        finally:
            actual.stdout.close(); actual.stderr.close()
