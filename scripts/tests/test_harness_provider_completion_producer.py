"""Prepared wiring controls; engine/HTTP evidence is explicitly synthetic."""

import json
from pathlib import Path
import sys
import threading
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as transport
from harness_provider_receipt import CompletedResponse
from test_harness_provider_credentials import KEY
from test_harness_provider_fixture import inputs
from test_harness_provider_response import event, output, process
from test_harness_provider_receipt import decoded


class CompletionProducerControls(unittest.TestCase):
    def test_fixed_producer_returns_bound_facts_and_exact_host_engine_evidence_once(self):
        with inputs() as (lease, source, runtime, body, ca, work):
            raw = output(); evidence = process(raw)
            with patch.object(monitor, '_run', return_value=(raw, b'', evidence)) as run:
                facts, actual = transport.dispatch_completed(lease, source, runtime, body, ca, 12345, work)
            self.assertIs(type(facts), CompletedResponse)
            self.assertTrue(facts.belongs_to(lease.request))
            self.assertEqual(facts.provider_response_id, 'resp_probe')
            self.assertEqual(facts.usage, {'input_tokens': 1, 'output_tokens': 1})
            self.assertIs(actual, evidence)
            self.assertEqual(run.call_count, 1)
            self.assertEqual(run.call_args.kwargs['_pass_fds'], (body.fd, ca.fd))
            self.assertIs(run.call_args.kwargs['_stdin_source'], source)
            evidence['output_tokens'] = 0
            self.assertEqual(facts.usage['output_tokens'], 1)
            self.assertFalse(facts.receipt()['accounting_authority'])
            self.assertNotIn(KEY, repr(facts) + json.dumps(facts.receipt()))
            self.assertNotIn('resp_probe', repr(facts) + json.dumps(facts.receipt()))

    def test_semantic_refusal_after_complete_transport_never_retries(self):
        with inputs() as (lease, source, runtime, body, ca, work):
            contradictory = decoded(); contradictory[-1]['response']['id'] = 'resp_wrong'
            incomplete = decoded()[:-1]
            for values in (contradictory, incomplete):
                raw = output(b''.join(event(value) for value in values))
                with patch.object(monitor, '_run', return_value=(raw, b'', process(raw))) as run:
                    with self.assertRaisesRegex(store.Refused, '^protected provider completion refused$'):
                        transport.dispatch_completed(lease, source, runtime, body, ca, 12345, work)
                    self.assertEqual(run.call_count, 1)
            lease.check(); source.check(); runtime.check(); body.check(); ca.check()

    def test_no_caller_dictionary_overrides_engine_or_response(self):
        with inputs() as (lease, source, runtime, body, ca, work), patch.object(monitor, '_run') as run:
            for extra in ({'process': {'child_exit': 0}}, {'response': {'usage': {'input_tokens': 0}}}):
                with self.assertRaises(TypeError):
                    transport.dispatch_completed(lease, source, runtime, body, ca, 12345, work, **extra)
            for bad_source, bad_runtime in (({}, runtime), (source, {})):
                with self.assertRaises(store.Refused):
                    transport.dispatch_completed(lease, bad_source, bad_runtime, body, ca, 12345, work)
            run.assert_not_called()

    def test_partial_engine_and_pending_cleanup_cannot_become_completion(self):
        with inputs() as (lease, source, runtime, body, ca, work):
            raw = output(); partial = process(raw); partial['output_complete'] = False
            with patch.object(monitor, '_run', return_value=(raw, b'', partial)) as run:
                with self.assertRaisesRegex(store.Refused, '^fixed protected TLS fixture refused$'):
                    transport.dispatch_completed(lease, source, runtime, body, ca, 12345, work)
                self.assertEqual(run.call_count, 1)
            pending = monitor.CleanupPending(object(), {'outcome': 'cleanup_unknown'})
            with patch.object(monitor, '_run', side_effect=pending) as run:
                with self.assertRaises(monitor.CleanupPending) as caught:
                    transport.dispatch_completed(lease, source, runtime, body, ca, 12345, work)
                self.assertIs(caught.exception, pending)
                self.assertEqual(run.call_count, 1)
            lease.check(); source.check(); runtime.check(); body.check(); ca.check()

    def test_cancellation_between_transport_and_completion_admission_has_no_retry(self):
        with inputs() as (lease, source, runtime, body, ca, work):
            raw = output(); cancellation = threading.Event(); lease.cancel = cancellation
            def cancelled(accepted, origin):
                cancellation.set()
                return CompletedResponse(accepted, origin)
            with patch.object(monitor, '_run', return_value=(raw, b'', process(raw))) as run, \
                    patch.object(transport, 'CompletedResponse', side_effect=cancelled):
                with self.assertRaisesRegex(store.Refused, '^protected provider completion refused$'):
                    transport.dispatch_completed(lease, source, runtime, body, ca, 12345, work)
                self.assertEqual(run.call_count, 1)


if __name__ == '__main__':
    unittest.main()
