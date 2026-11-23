"""Actual seven-source producer inputs/local synthetic key; runtime/engine simulated.

Subjects: harness_system_worker_session.py, harness_provider_system.py.
No external credential, provider query, billing or VM qualification.
"""
import copy
from contextlib import contextmanager
from dataclasses import replace
import json
import os
from pathlib import Path
import pickle
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path[:0] = [str(Path(__file__).resolve().parents[1])]
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_system as transport
import harness_runtime_dependencies as dependencies
import harness_system_worker_session as worker
from harness_guest_call import GuestCallOffer
from test_harness_command_cleanup import child
from test_harness_provider_credentials import KEY
from test_harness_provider_fixture import PublicTool
from test_harness_provider_response import output, process
from test_harness_system_input import protected_inputs
from test_harness_worker_session import PublicPython


def key(profile):
    profile.credential_directory.create_file('api-key.json', json.dumps({
        'kind': 'api-key', 'version': profile.settings.credential_version, 'value': KEY,
    }).encode(), maximum=1024)


@contextmanager
def runtimes():
    with patch.object(worker, 'WorkerPythonRuntime', side_effect=PublicPython) as python, \
            patch.object(transport, 'Executable', PublicTool), \
            patch.object(transport, 'qualify_runtime', return_value={'synthetic': True}) as query:
        yield python, query


def session(values, **options):
    capsule, profile, work, _, _, offer = values
    return worker.SystemWorkerSession(options.pop('profile', profile.relative),
        options.pop('work', work.relative), deadline=options.pop('deadline', time.monotonic()+5),
        cancel=options.pop('cancel', threading.Event()),
        input_capsule=options.pop('capsule', capsule), call_offer=options.pop('offer', offer), **options)


def group_contains(error, original):
    return error is original or isinstance(error, BaseExceptionGroup) and any(
        group_contains(item, original) for item in error.exceptions)


class SystemWorkerSessionControls(unittest.TestCase):
    def test_actual_sources_match_before_simulated_queries_and_one_local_synthetic_key_read(self):
        with protected_inputs() as values, runtimes() as (python, query), patch.object(monitor, '_run') as run:
            capsule, profile, _, _, _, _ = values
            key(profile)
            owned = session(values)
            try:
                with owned:
                    self.assertEqual(owned.lease.reads, 1)
                    self.assertIs(owned.source.lease, owned.lease)
                    self.assertIs(owned.call._source_owner, owned)
                    self.assertIs(owned.call._request, owned.request)
                    self.assertFalse(owned.call.used)
                    self.assertEqual((query.call_count, python.call_count), (1, 1))
                    self.assertEqual(os.listdir(owned.work.fd), ['request.json'])
                    self.assertNotIn(KEY, repr(owned))
                    fds = (owned.profile.fd, owned.profile.directory.fd, owned.profile.credential_directory.fd,
                           owned.profile.attempts.fd, owned.profile.root.fd, owned.work.fd, owned.body.fd,
                           owned.lease.fd, owned.source.fd)
                    for received, actual in zip(capsule._fds, (owned.work.fd, owned.body.fd, owned.profile.fd,
                            owned.profile.directory.fd, owned.profile.credential_directory.fd,
                            owned.profile.attempts.fd, owned.profile.root.fd)):
                        a, b = os.fstat(received), os.fstat(actual)
                        self.assertEqual((a.st_dev, a.st_ino), (b.st_dev, b.st_ino))
                    for operation in (copy.copy, copy.deepcopy, pickle.dumps):
                        with self.assertRaises(TypeError):
                            operation(owned)
                    with self.assertRaises(AttributeError):
                        owned.deadline = time.monotonic()+30
                    with self.assertRaises(TypeError):
                        owned.__init__('a', 'b', deadline=time.monotonic()+5,
                            cancel=threading.Event(), input_capsule=capsule, call_offer=values[-1])
                    with self.assertRaises(store.Refused):
                        transport.PreparedSystemCall(owned.lease, owned.source, owned.runtime,
                            owned.body, owned.work, _source_owner=owned)
                for fd in fds:
                    with self.assertRaises(OSError):
                        os.fstat(fd)
                capsule.check()
                profile.check()
                run.assert_not_called()
            finally:
                owned.close()

    def test_copies_foreign_labels_and_missing_custody_refuse_before_queries_or_key(self):
        for case in ('scope', 'sequence', 'bool', 'bytes', 'output', 'hash', 'closed',
                     'foreign', 'missing', 'offer', 'work-copy', 'profile-copy'):
            with self.subTest(case=case), protected_inputs() as values, \
                    patch.object(worker, 'WorkerPythonRuntime') as python, \
                    patch.object(worker, 'SystemRuntime') as runtime, patch.object(worker, 'CredentialLease') as lease:
                capsule, profile, work, body, request, offer = values
                options = {}
                if case == 'closed':
                    capsule.close()
                elif case == 'foreign':
                    options['capsule'] = object()
                elif case == 'missing':
                    options['capsule'] = None
                elif case == 'offer':
                    options['offer'] = None
                elif case == 'work-copy':
                    with profile.attempts.walk('equal-copy', create=True, private=True) as other:
                        other.create_file('request.json', request.encoded)
                        options.update(work=other.relative, offer=replace(offer, work=other.relative))
                elif case == 'profile-copy':
                    profile.directory.create_file('equal-provider.json', profile.directory.read_file(profile.name))
                    options['profile'] = profile.directory.relative + '/equal-provider.json'
                else:
                    fields = {'scope': {'scope_id': 'foreign'}, 'sequence': {'sequence': 2},
                              'bool': {'sequence': True}, 'bytes': {'request_bytes': offer.request_bytes+1},
                              'output': {'output_tokens': offer.output_tokens-1}, 'hash': {'request_sha256': '0'*64}}
                    options['offer'] = replace(offer, **fields[case])
                with self.assertRaises(store.Refused):
                    session(values, **options)
                python.assert_not_called()
                runtime.assert_not_called()
                lease.assert_not_called()
                self.assertEqual(os.listdir(profile.credential_directory.fd), [])

    def test_source_and_cancel_checks_repeat_between_queries_before_key_and_on_use(self):
        for case in ('pre-cancel', 'missing-cancel', 'callable-cancel', 'after-python', 'after-runtime', 'after-prepare'):
            with self.subTest(case=case), protected_inputs() as values, runtimes(), \
                    patch.object(worker, 'CredentialLease', wraps=worker.CredentialLease) as lease:
                capsule, profile, _, _, _, _ = values
                key(profile)
                cancel = threading.Event()
                if case in ('pre-cancel', 'missing-cancel', 'callable-cancel'):
                    if case == 'pre-cancel':
                        cancel.set()
                    else:
                        cancel = None if case == 'missing-cancel' else lambda: False
                    with patch.object(worker, 'WorkerPythonRuntime') as python:
                        with self.assertRaises(store.Refused):
                            session(values, cancel=cancel)
                        python.assert_not_called()
                    lease.assert_not_called()
                elif case == 'after-python':
                    def python(*args, **kwargs):
                        value = PublicPython(*args, **kwargs)
                        capsule.close()
                        return value
                    with patch.object(worker, 'WorkerPythonRuntime', side_effect=python), \
                            patch.object(worker, 'SystemRuntime') as runtime:
                        with self.assertRaises(store.Refused):
                            session(values, cancel=cancel)
                        runtime.assert_not_called()
                    lease.assert_not_called()
                elif case == 'after-runtime':
                    def query(*args, **kwargs):
                        capsule.close()
                        return {'synthetic': True}
                    with patch.object(transport, 'qualify_runtime', side_effect=query):
                        with self.assertRaises(store.Refused):
                            session(values, cancel=cancel)
                    lease.assert_not_called()
                else:
                    # The actual CredentialLease type gate must see its class,
                    # not the surrounding constructor spy, for this positive.
                    with patch.object(worker, 'CredentialLease', new=transport.CredentialLease):
                        with session(values, cancel=cancel) as owned:
                            capsule.close()
                            with self.assertRaises(store.Refused):
                                owned.check()

    def test_original_source_custody_is_rechecked_after_engine_wait_before_spawn(self):
        with protected_inputs() as values, runtimes():
            key(values[1])
            with session(values) as owned:
                call = owned.call
                starts = []
                def engine(*args, **kwargs):
                    values[0].close()
                    kwargs['_before_spawn']()
                    starts.append(True)
                    self.fail('source closure reached provider spawn')
                with patch.object(monitor, '_run', side_effect=engine) as run:
                    with self.assertRaises(store.Refused):
                        call.dispatch_completed()
                    self.assertTrue(call.used)
                    self.assertEqual(starts, [])
                    with self.assertRaises(store.Refused):
                        call.dispatch_completed()
                    self.assertEqual(run.call_count, 1)

    def test_filtered_completion_stays_bound_to_original_request_and_once_call(self):
        with protected_inputs() as values, runtimes():
            key(values[1])
            with session(values) as owned:
                call = owned.call
                raw = output()
                observed = process(raw)
                with patch.object(monitor, '_run', return_value=(raw, b'', observed)) as run:
                    completed, actual = call.dispatch_completed()
                    self.assertIs(actual, observed)
                    self.assertTrue(completed.belongs_to(owned.request))
                    self.assertFalse(completed.receipt()['authorization_qualified'])
                    with self.assertRaises(store.Refused):
                        call.dispatch_completed()
                    self.assertEqual(run.call_count, 1)
                    self.assertIs(run.call_args.kwargs['_stdin_source'], owned.source)
                    self.assertEqual(run.call_args.kwargs['_pass_fds'], (owned.body.fd,))
            values[0].check()

    def test_pending_queries_and_transport_keep_original_capsule_and_sources_until_reaped(self):
        for case in ('query', 'group-query', 'public-query', 'transport'):
            actual = child()
            try:
                with self.subTest(case=case), protected_inputs() as values, runtimes(), \
                        patch.object(worker, 'CredentialLease', wraps=worker.CredentialLease) as lease:
                    capsule, profile, _, _, _, _ = values
                    key(profile)
                    pending = monitor.CleanupPending(actual, {'outcome': 'cleanup_unknown'})
                    extra = OSError('controlled original query cleanup failure')
                    seen = []
                    def reaped(process):
                        self.assertIs(process, actual)
                        capsule.check()
                        profile.check()
                        python = PublicPython.instances[-1]
                        self.assertFalse(python.closed)
                        python.work.check()
                        if case == 'transport':
                            owned.lease.check()
                            owned.source.check()
                            owned.body.check()
                        seen.append(True)
                        process.returncode = -15
                    with patch.object(dependencies, 'kill_and_reap', side_effect=reaped):
                        if case == 'transport':
                            with patch.object(worker, 'CredentialLease', new=transport.CredentialLease):
                                with self.assertRaises(BaseExceptionGroup) as caught:
                                    with session(values) as owned:
                                        call = owned.call
                                        with patch.object(monitor, '_run', side_effect=pending):
                                            call.dispatch_completed()
                                self.assertTrue(call.used)
                        else:
                            if case == 'public-query':
                                def query(_runtime, work, **kwargs):
                                    error = dependencies.PublicCommandCleanupPending(actual, work)
                                    error._remember(extra)
                                    raise error
                                failure = None
                            else:
                                failure = BaseExceptionGroup('controlled original query causes', [pending, extra]) if case == 'group-query' else pending
                                def query(*args, **kwargs):
                                    raise failure
                            with patch.object(transport, 'qualify_runtime', side_effect=query):
                                with self.assertRaises(BaseExceptionGroup) as caught:
                                    session(values)
                            lease.assert_not_called()
                        if case != 'public-query':
                            self.assertTrue(group_contains(caught.exception, pending))
                        if case in ('group-query', 'public-query'):
                            self.assertTrue(group_contains(caught.exception, extra))
                    self.assertEqual(seen, [True])
                    self.assertTrue(actual.stdout.closed and actual.stderr.closed)
                    self.assertTrue(PublicPython.instances[-1].closed)
                    capsule.check()
                    profile.check()
            finally:
                actual.stdout.close()
                actual.stderr.close()

    def test_primary_use_and_released_close_causes_survive_without_closing_capsule(self):
        with protected_inputs() as values, runtimes():
            key(values[1])
            owned = session(values)
            primary = store.Refused('controlled original consumer refusal')
            cleanup = OSError('controlled released runtime close failure')
            native_close = transport.SystemRuntime.close
            def close(runtime):
                native_close(runtime)
                raise cleanup
            with patch.object(transport.SystemRuntime, 'close', new=close):
                with self.assertRaises(BaseExceptionGroup) as caught:
                    with owned:
                        raise primary
            self.assertTrue(group_contains(caught.exception, primary))
            self.assertTrue(group_contains(caught.exception, cleanup))
            self.assertTrue(owned._closed)
            values[0].check()
            owned.close()


if __name__ == '__main__':
    unittest.main()
