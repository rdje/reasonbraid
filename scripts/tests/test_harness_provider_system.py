"""Offline system transport controls; engine/runtime observations are synthetic."""

import copy
from concurrent.futures import ThreadPoolExecutor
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

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as fixture_transport
import harness_provider_system as transport
from harness_provider_credentials import CredentialLease, ValidatedRequest
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_stdin import CredentialStdin
from test_harness_monitored_worker import fixture
from test_harness_provider_credentials import KEY, frame
from test_harness_provider_fixture import PublicTool
from test_harness_provider_profile import profile_file
from test_harness_provider_response import event, output, process

TARGET = 'https://api.example.com/v1/responses'


@contextmanager
def inputs(target=TARGET):
    with fixture() as work:
        relative, value = profile_file(work)
        value['endpoint'] = target
        os.unlink('provider.json', dir_fd=work.fd)
        work.create_file('provider.json', json.dumps(value).encode())
        with QualifiedProviderProfile(relative) as profile:
            profile.credential_directory.create_file('api-key.json', json.dumps({
                'kind': 'api-key', 'version': value['credential']['version'], 'value': KEY,
            }).encode(), maximum=1024)
            request = ValidatedRequest(profile, frame(profile))
            cancel = threading.Event()
            with CredentialLease(profile, request, deadline=time.monotonic() + 5, cancel=cancel) as lease:
                work.create_file('request.json', request.encoded, maximum=2 * 1024 * 1024)
                with patch.object(transport, 'Executable', PublicTool), \
                        patch.object(transport, 'qualify_runtime', return_value={'synthetic_query': True}), \
                        transport.SystemRuntime(work) as runtime, \
                        transport.HeldBytes(work, 'request.json', request.encoded, maximum=2 * 1024 * 1024) as body, \
                        CredentialStdin(lease) as source:
                    yield lease, source, runtime, body, work


class SystemProviderControls(unittest.TestCase):
    def test_exact_recipe_uses_original_stdin_one_body_fd_and_system_trust(self):
        with inputs() as values:
            lease, source, runtime, body, work = values
            call = transport.PreparedSystemCall(*values)
            raw = output()
            actual = process(raw)
            with patch.object(monitor, '_run', return_value=(raw, b'', actual)) as run:
                completed, evidence = call.dispatch_completed()
                args, actual_work, limits = run.call_args.args
                self.assertIs(actual_work, work)
                self.assertEqual(args[:2], [str(runtime.path), '-q'])
                self.assertEqual(args[-1], TARGET)
                for flag, expected in (('--proto', '=https'), ('--noproxy', '*'),
                                       ('--retry', '0'), ('--tlsv1.3', '--tls-max'),
                                       ('--tls-max', '1.3'), ('--config', '-'),
                                       ('--data-binary', '@/dev/fd/' + str(body.fd))):
                    self.assertEqual(args.count(flag), 1)
                    self.assertEqual(args[args.index(flag) + 1], expected)
                for forbidden in ('--cacert', '--capath', '--ca-native', '--connect-to', '--resolve',
                                  '--proxy', '--location', '--insecure', '--netrc', '--cert', '--key'):
                    self.assertNotIn(forbidden, args)
                self.assertNotIn(KEY, str(args))
                self.assertEqual(run.call_args.kwargs['_pass_fds'], (body.fd,))
                self.assertIs(run.call_args.kwargs['_stdin_source'], source)
                self.assertIs(run.call_args.kwargs['cancel'], lease.cancel)
                self.assertLessEqual(limits.deadline, lease.deadline)
                self.assertEqual(limits.output_bytes, 16384)
                self.assertIs(evidence, actual)
                self.assertTrue(completed.belongs_to(lease.request))
                self.assertFalse(completed.receipt()['authorization_qualified'])
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                self.assertEqual(run.call_count, 1)

    def test_preparation_is_immutable_private_nontransferable_and_starts_no_child(self):
        with inputs() as values, patch.object(monitor, '_run') as run:
            call = transport.PreparedSystemCall(*values)
            self.assertEqual(call.request_bytes, len(values[0].request.encoded))
            self.assertEqual(call.output_limit, 2048)
            self.assertEqual(call.response_limit, 16384)
            self.assertFalse(call.used)
            self.assertNotIn(KEY, repr(call))
            for operation in (copy.copy, copy.deepcopy, pickle.dumps):
                with self.assertRaises(TypeError):
                    operation(call)
            with self.assertRaises(AttributeError):
                call._endpoint = 'https://elsewhere.example.com/v1/responses'
            with self.assertRaises(AttributeError):
                del call._inputs
            with self.assertRaises(TypeError):
                call.__init__(*values)
            with self.assertRaises(TypeError):
                call.dispatch_completed(process={})
            with self.assertRaises(AttributeError):
                values[2]._curl = object()
            with self.assertRaises(TypeError):
                values[2].__init__(values[4])
            run.assert_not_called()

    def test_fixed_fixture_and_system_transport_families_do_not_interchange(self):
        with inputs() as values, patch.object(monitor, '_run') as run:
            lease, source, runtime, body, work = values
            for replacement in ((object(), source, runtime, body, work),
                                (lease, object(), runtime, body, work),
                                (lease, source, runtime._curl, body, work),
                                (lease, source, runtime, object(), work),
                                (lease, source, runtime, body, object())):
                with self.assertRaises(store.Refused):
                    transport.PreparedSystemCall(*replacement)
            with self.assertRaises(store.Refused):
                fixture_transport.preflight(lease, source, runtime, body, body, 12345, work)
            run.assert_not_called()
        for target in (fixture_transport.ENDPOINT,
                       'https://provider.example.invalid:443/v1/responses'):
            with inputs(target) as values, patch.object(monitor, '_run') as run:
                with self.assertRaises(store.Refused):
                    transport.PreparedSystemCall(*values)
                run.assert_not_called()

    def test_changed_original_inputs_refuse_before_child_and_remain_consumed(self):
        for case in ('runtime', 'body', 'request', 'endpoint', 'cancel', 'deadline', 'stdin'):
            with self.subTest(case=case), inputs() as values, patch.object(monitor, '_run') as run:
                lease, source, runtime, body, work = values
                call = transport.PreparedSystemCall(*values)
                if case == 'runtime':
                    runtime.close()
                elif case == 'body':
                    os.rename('request.json', 'original.json', src_dir_fd=work.fd, dst_dir_fd=work.fd)
                    work.create_file('request.json', body.expected, maximum=2 * 1024 * 1024)
                elif case == 'request':
                    lease.request = ValidatedRequest(lease.profile, frame(lease.profile))
                elif case == 'endpoint':
                    lease.profile.settings = replace(lease.profile.settings, endpoint='https://other.example.com/v1/responses')
                elif case == 'cancel':
                    lease.cancel.set()
                elif case == 'deadline':
                    lease.deadline = time.monotonic() - 1
                else:
                    source.close()
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                self.assertTrue(call.used)
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                run.assert_not_called()

    def test_actual_engine_return_is_filtered_with_no_raw_reflection_or_retry(self):
        reflected = output(event({'type': 'response.completed', 'text': KEY}))
        incomplete = process(output())
        incomplete['outcome'] = 'cleanup_unknown'
        for raw, diagnostic, evidence in ((reflected, b'', process(reflected)),
                                           (output(), b'private provider diagnostic', process(output())),
                                           (output(), b'', incomplete),
                                           (output(event({'type': 'response.completed'})), b'',
                                            process(output(event({'type': 'response.completed'}))))):
            with inputs() as values:
                call = transport.PreparedSystemCall(*values)
                with patch.object(monitor, '_run', return_value=(raw, diagnostic, evidence)) as run:
                    with self.assertRaisesRegex(store.Refused, '^protected system provider call refused$'):
                        call.dispatch_completed()
                    with self.assertRaises(store.Refused):
                        call.dispatch_completed()
                    self.assertEqual(run.call_count, 1)

    def test_concurrent_consumers_attempt_exactly_one_original_engine_call(self):
        with inputs() as values:
            call = transport.PreparedSystemCall(*values)
            barrier = threading.Barrier(2)
            def consume():
                barrier.wait(timeout=2)
                try:
                    return call.dispatch_completed()[0]
                except store.Refused:
                    return None
            raw = output()
            with patch.object(monitor, '_run', return_value=(raw, b'', process(raw))) as run:
                with ThreadPoolExecutor(max_workers=2) as pool:
                    futures = [pool.submit(consume) for _ in range(2)]
                    results = [future.result(timeout=3) for future in futures]
                self.assertEqual(sum(result is not None for result in results), 1)
                self.assertEqual(run.call_count, 1)

    def test_pending_cleanup_transfers_same_owner_and_never_restarts(self):
        with inputs() as values:
            call = transport.PreparedSystemCall(*values)
            pending = monitor.CleanupPending(object(), {'outcome': 'cleanup_unknown'})
            with patch.object(monitor, '_run', side_effect=pending) as run:
                with self.assertRaises(monitor.CleanupPending) as error:
                    call.dispatch_completed()
                self.assertIs(error.exception, pending)
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                self.assertEqual(run.call_count, 1)
            call.check()  # Original inputs remain held for the actual cleanup owner.

    def test_original_inputs_are_rechecked_after_engine_waits_before_spawn(self):
        with inputs() as values:
            call = transport.PreparedSystemCall(*values)
            starts = []
            def delayed_engine(*args, **kwargs):
                values[0].cancel.set()
                before = kwargs['_before_spawn']
                self.assertIs(before.__self__, call)
                before()
                starts.append(True)
                self.fail('changed original input reached provider spawn')
            with patch.object(monitor, '_run', side_effect=delayed_engine) as run:
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                self.assertTrue(call.used)
                self.assertEqual(starts, [])
                self.assertEqual(run.call_count, 1)

    def test_runtime_query_is_original_and_closes_executable_on_failure(self):
        with fixture() as work, \
                patch.object(transport, 'qualify_runtime', side_effect=store.Refused('query refused')) as query:
            opened = []
            def create(name):
                value = PublicTool(name)
                opened.append(value)
                return value
            with patch.object(transport, 'Executable', side_effect=create):
                with self.assertRaises(store.Refused):
                    transport.SystemRuntime(work)
            self.assertEqual(len(opened), 1)
            self.assertEqual(opened[0].name, 'provider-curl')
            self.assertTrue(opened[0].closed)
            self.assertIs(query.call_args.args[0], opened[0])
            self.assertIs(query.call_args.args[1], work)

    def test_runtime_preserves_original_query_and_cleanup_failures(self):
        primary = store.Refused('query refused')
        cleanup = OSError('close failed')
        with fixture() as work, patch.object(transport, 'Executable') as constructor, \
                patch.object(transport, 'qualify_runtime', side_effect=primary):
            constructor.return_value.close.side_effect = cleanup
            with self.assertRaises(BaseExceptionGroup) as error:
                transport.SystemRuntime(work)
            self.assertEqual(error.exception.exceptions, (primary, cleanup))
            constructor.return_value.close.assert_called_once_with()

    def test_runtime_exit_preserves_original_use_and_cleanup_failures(self):
        primary = store.Refused('original use refused')
        cleanup = OSError('close failed')
        with fixture() as work, patch.object(transport, 'Executable') as constructor, \
                patch.object(transport, 'qualify_runtime', return_value={'synthetic_query': True}):
            runtime = transport.SystemRuntime(work)
            constructor.return_value.close.side_effect = cleanup
            with self.assertRaises(BaseExceptionGroup) as error:
                with runtime:
                    raise primary
            self.assertEqual(error.exception.exceptions, (primary, cleanup))
            constructor.return_value.close.assert_called_once_with()
