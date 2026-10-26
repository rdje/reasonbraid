"""Single-use fixture controls; child/runtime evidence is synthetic."""

import copy
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import pickle
import sys
import threading
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_prepared_provider import PreparedFixtureCall
from harness_provider_credentials import ValidatedRequest
from test_harness_provider_credentials import KEY, frame
from test_harness_provider_fixture import inputs
from test_harness_provider_response import event, output, process


def prepare(values):
    lease, source, runtime, body, ca, work = values
    return PreparedFixtureCall(lease, source, runtime, body, ca, 12345, work)


class PreparedProviderControls(unittest.TestCase):
    def test_no_child_preparation_keeps_private_inputs_immutable_and_nontransferable(self):
        with inputs() as values, patch.object(monitor, '_run') as run:
            call = prepare(values)
            self.assertEqual(call.request_bytes, len(values[0].request.encoded))
            self.assertEqual(call.output_limit, 2048)
            self.assertFalse(call.used)
            self.assertNotIn(KEY, repr(call))
            with self.assertRaises(AttributeError):
                call._inputs = ()
            with self.assertRaises(AttributeError):
                del call._inputs
            for operation in (copy.copy, copy.deepcopy, pickle.dumps):
                with self.assertRaises(TypeError):
                    operation(call)
            with self.assertRaises(TypeError):
                call.__init__(*values[:5], 12345, values[5])
            with self.assertRaises(TypeError):
                call.dispatch_completed(process={'outcome': 'completed'})
            with self.assertRaises(store.Refused):
                PreparedFixtureCall(values[0], object(), *values[2:5], 12345, values[5])
            run.assert_not_called()

    def test_completion_uses_original_request_stdin_fds_and_engine_evidence_once(self):
        with inputs() as values:
            call = prepare(values)
            raw = output(); evidence = process(raw)
            with patch.object(monitor, '_run', return_value=(raw, b'', evidence)) as run:
                facts, actual = call.dispatch_completed()
                self.assertTrue(facts.belongs_to(values[0].request))
                self.assertIs(actual, evidence)
                self.assertIs(run.call_args.kwargs['_stdin_source'], values[1])
                self.assertEqual(run.call_args.kwargs['_pass_fds'], (values[3].fd, values[4].fd))
                self.assertFalse(facts.receipt()['authorization_qualified'])
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                self.assertEqual(run.call_count, 1)
            self.assertTrue(call.used)
            values[0].check(); values[1].check(); values[2].check()

    def test_concurrent_consumers_allow_exactly_one_engine_attempt(self):
        with inputs() as values:
            call = prepare(values)
            raw = output(); barrier = threading.Barrier(2)
            def consume():
                barrier.wait(timeout=2)
                try:
                    return call.dispatch_completed()[0]
                except store.Refused:
                    return None
            with patch.object(monitor, '_run', return_value=(raw, b'', process(raw))) as run:
                with ThreadPoolExecutor(max_workers=2) as pool:
                    futures = [pool.submit(consume) for _ in range(2)]
                    results = [future.result(timeout=3) for future in futures]
                self.assertEqual(sum(value is not None for value in results), 1)
                self.assertEqual(run.call_count, 1)
            self.assertTrue(call.used)

    def test_identical_bytes_new_request_object_cannot_replace_original(self):
        with inputs() as values, patch.object(monitor, '_run') as run:
            lease = values[0]; call = prepare(values)
            original = lease.request
            lease.request = ValidatedRequest(lease.profile, frame(lease.profile))
            self.assertEqual(lease.request.encoded, original.encoded)
            with self.assertRaises(store.Refused):
                call.dispatch_completed()
            lease.request = original
            with self.assertRaises(store.Refused):
                call.dispatch_completed()
            self.assertTrue(call.used)
            run.assert_not_called()

    def test_closed_cancelled_and_changed_inputs_consume_without_starting_child(self):
        for case in ('closed', 'cancelled', 'body'):
            with self.subTest(case=case), inputs() as values, patch.object(monitor, '_run') as run:
                call = prepare(values)
                if case == 'closed':
                    values[2].close()
                elif case == 'cancelled':
                    values[0].cancel = threading.Event()
                    values[0].cancel.set()
                else:
                    values[3].expected = b'changed'
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                self.assertTrue(call.used)
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                run.assert_not_called()

    def test_cleanup_pending_propagates_same_custody_and_cannot_retry(self):
        with inputs() as values:
            call = prepare(values)
            pending = monitor.CleanupPending(object(), {'outcome': 'cleanup_unknown'})
            with patch.object(monitor, '_run', side_effect=pending) as run:
                with self.assertRaises(monitor.CleanupPending) as error:
                    call.dispatch_completed()
                self.assertIs(error.exception, pending)
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                self.assertEqual(run.call_count, 1)
            call.check()
            self.assertTrue(call.used)

    def test_semantic_refusal_after_transport_cannot_restart_engine(self):
        with inputs() as values:
            call = prepare(values)
            raw = output(event({'type': 'response.completed'}))
            with patch.object(monitor, '_run', return_value=(raw, b'', process(raw))) as run:
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                with self.assertRaises(store.Refused):
                    call.dispatch_completed()
                self.assertEqual(run.call_count, 1)
            self.assertTrue(call.used)
