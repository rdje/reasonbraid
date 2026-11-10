"""Closed family/once DATA controls; actual native evidence is a separate probe."""
import copy
from contextlib import contextmanager
from dataclasses import replace
import json
from pathlib import Path
import pickle
import sys
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_mailbox_transport as mailbox
from harness_mailbox_fixture import full_response
from harness_mailbox_request_inputs import MailboxValidatedRequest
import harness_private_store as store
from harness_provider_credentials import CredentialLease
import harness_provider_fixture as transport
from harness_provider_receipt import CompletedResponse
import harness_provider_response as response
from harness_provider_stdin import CredentialStdin
from test_harness_mailbox_request_inputs import profile_fixture, original_input, request_bytes, call_data, KEY
from test_harness_provider_credentials import key_fixture
from test_harness_provider_fixture import PublicTool, CA
from test_harness_provider_response import output, process, lease as generic_lease, event
from probe_harness_provider_fixture import server

ANSWER = '\x01'*65536


@contextmanager
def inputs():
    with profile_fixture() as (work, profile, _, _):
        original = original_input(full=True)
        raw = request_bytes(original)
        request = MailboxValidatedRequest(profile, raw, call_data(work, raw, original))
        with CredentialLease(profile, request, deadline=time.monotonic()+20) as key:
            work.create_file('request.json', raw, maximum=2*1024*1024)
            work.create_file('certificate.pem', CA)
            with mock.patch.object(transport, 'Executable', PublicTool), \
                    mock.patch.object(transport, 'qualify_runtime', return_value={'query':True}), \
                    transport.FixtureRuntime(work) as runtime, \
                    transport.HeldBytes(work, 'request.json', raw, maximum=2*1024*1024) as body, \
                    transport.HeldBytes(work, 'certificate.pem', CA, maximum=4096) as ca, \
                    CredentialStdin(key) as source:
                yield key, source, runtime, body, ca, work


def full_packet():
    return output(full_response(ANSWER))


def padded_response(maximum):
    body = full_response(ANSWER)
    parts = [body]
    remaining = maximum-len(body)
    while remaining:
        count = min(4096, remaining)
        if 0 < remaining-count < 3:
            count -= 3
        assert count >= 3
        parts.append(b':' + b'x'*(count-3) + b'\n\n')
        remaining -= count
    return b''.join(parts)


class MailboxTransportControls(unittest.TestCase):
    def test_full_response_and_completion_preserve_actual_request_identity_after_key_close(self):
        with inputs() as (key, _, _, _, _, _):
            raw = full_packet()
            self.assertEqual(len(full_response(ANSWER)), 1181558)
            self.assertGreater(len(raw), response.MAX_RESPONSE_BYTES)
            accepted = response.AcceptedStream(key, raw, b'', process(raw))
            self.assertEqual(accepted.body, full_response(ANSWER))
            facts = CompletedResponse(accepted, key)
            request = key.request
            self.assertEqual(facts.response_body_for(request), full_response(ANSWER))
            self.assertEqual(accepted.events[-1]['response']['output'][0]['content'][0]['text'], ANSWER)
            self.assertFalse(facts.receipt()['accounting_authority'])
            key.close()
            self.assertEqual(facts.response_body_for(request), full_response(ANSWER))
            with self.assertRaises(store.Refused): facts.response_body_for(object())

    def test_exact_mailbox_ceiling_and_plus_one_keep_metadata_stderr_and_child_checks(self):
        body = padded_response(mailbox.MAX_RESPONSE_BYTES)
        self.assertEqual(len(body), mailbox.MAX_RESPONSE_BYTES)
        with inputs() as (key, _, _, _, _, _):
            raw = output(body)
            self.assertEqual(response.AcceptedStream(key, raw, b'', process(raw)).body, body)
            for bad in (output(body+b' '), output(metadata=b'x'*1025)):
                with self.assertRaises(store.Refused): response.AcceptedStream(key, bad, b'', process(bad))
            for field, value in (('output_complete', False), ('direct_child_reaped', False),
                                 ('group_signals_confirmed', False), ('output_observed_bytes', len(raw)+1)):
                data = process(raw); data[field] = value
                with self.assertRaises(store.Refused): response.AcceptedStream(key, raw, b'', data)
            with self.assertRaises(store.Refused): response.AcceptedStream(key, raw, b'private', process(raw))

    def test_legacy_response_parser_and_lease_keep_their_original_smaller_ceiling(self):
        raw = full_packet()
        with self.assertRaises(store.Refused): response.split_metadata(raw)
        with key_fixture() as (_, profile, _), generic_lease(profile) as key:
            self.assertEqual(response._response_limit(key.request), response.MAX_RESPONSE_BYTES)
            with self.assertRaises(store.Refused): response.AcceptedStream(key, raw, b'', process(raw))
        with self.assertRaises(store.Refused): response._response_limit(object())

    def test_decoded_reflection_remains_refused_for_mailbox_family(self):
        with inputs() as (key, _, _, _, _, _):
            baseline = event({'type':'response.completed', 'text':'accepted data only'})
            response.AcceptedStream(key, output(baseline), b'', process(output(baseline)))
            escaped = ''.join(f'\\u{ord(char):04x}' for char in KEY)
            body = ('data: {"type":"response.completed","text":"'+escaped+'"}\n\n').encode()
            raw = output(body)
            self.assertNotIn(KEY.encode(), raw)
            with self.assertRaises(store.Refused): response.AcceptedStream(key, raw, b'', process(raw))

    def test_once_fixed_transport_keeps_raw_fd_inputs_and_family_bound(self):
        with inputs() as (key, source, runtime, body, ca, work):
            prepared = mailbox.MailboxPreparedFixtureCall(key, source, runtime, body, ca, 12345, work)
            raw = full_packet()
            with mock.patch.object(mailbox.monitor, '_run', return_value=(raw, b'', process(raw))) as run:
                facts = prepared.dispatch_completed()
                self.assertTrue(prepared.used)
                self.assertEqual(facts.response_body_for(key.request), full_response(ANSWER))
                args, keywords = run.call_args
                self.assertEqual(args[0], transport.arguments(runtime, 12345, body, ca))
                self.assertEqual(args[2].output_bytes, mailbox.OUTPUT_BYTES)
                self.assertIs(keywords['_stdin_source'], source)
                self.assertEqual(keywords['_pass_fds'], (body.fd, ca.fd))
                self.assertIs(keywords['_admission'], mailbox._admit)
                self.assertIsNone(keywords['_before_spawn']())
                with self.assertRaises(store.Refused): prepared.dispatch_completed()
                self.assertEqual(run.call_count, 1)
            self.assertEqual(prepared.private_causes, ())
            self.assertEqual(prepared.process_data, process(raw))
            for action in (lambda: copy.copy(prepared), lambda: copy.deepcopy(prepared),
                           lambda: pickle.dumps(prepared), lambda: setattr(prepared, '_request', object())):
                with self.assertRaises((TypeError, AttributeError)): action()
            self.assertNotIn(KEY, repr(prepared))

    def test_refusal_consumes_once_and_retains_first_cause_before_engine(self):
        with inputs() as (key, source, runtime, body, ca, work):
            prepared = mailbox.MailboxPreparedFixtureCall(key, source, runtime, body, ca, 12345, work)
            key.close()
            with mock.patch.object(mailbox.monitor, '_run', side_effect=AssertionError('no native engine on refusal')) as run:
                with self.assertRaises(store.Refused) as first: prepared.dispatch_completed()
                self.assertTrue(prepared.used)
                self.assertIs(prepared.private_causes[0], first.exception)
                with self.assertRaises(store.Refused): prepared.dispatch_completed()
                self.assertIs(prepared.private_causes[0], first.exception)
                run.assert_not_called()
        with self.assertRaises(store.Refused):
            mailbox.MailboxPreparedFixtureCall(object(), None, None, None, None, 1, None)

    def test_private_output_admission_delegates_all_other_existing_limits(self):
        limits = mailbox.monitor.Limits(2, 128*1024*1024, time.monotonic()+5,
                                       output_bytes=mailbox.OUTPUT_BYTES)
        arguments = ['fixed-physical-test-argv']
        with mock.patch.object(mailbox.monitor, 'admit') as base:
            mailbox._admit(arguments, limits, 'monitored', 'trusted-direct-process', None)
            called = base.call_args.args
            self.assertIs(called[0], arguments)
            self.assertEqual(called[1], replace(limits, output_bytes=16384))
            self.assertEqual(called[2:], ('monitored', 'trusted-direct-process', None))
            for size in (True, 16384, mailbox.OUTPUT_BYTES-1, mailbox.OUTPUT_BYTES+1):
                with self.assertRaises(store.Refused):
                    mailbox._admit(arguments, replace(limits, output_bytes=size), 'monitored', 'trusted-direct-process', None)
            self.assertEqual(base.call_count, 1)
        with self.assertRaises(store.Refused):
            mailbox.monitor.admit(arguments, limits, 'monitored', 'trusted-direct-process', None)

    def test_mailbox_fixture_selector_refuses_incompatible_modes_before_tls_material(self):
        with inputs() as (key, _, _, _, _, _):
            invalid = [{'mailbox_answer':value} for value in (True, False, '', 'x'*65537, '\ud800')]
            invalid += [{'mailbox_answer':ANSWER, **value} for value in (
                {'case':'status'}, {'tls_version':'1.2-only'}, {'distinct_task_answers':True},
                {'missing_task_answer':True}, {'action_mode':'filesystem'}, {'redirect_port':12345})]
            with mock.patch('probe_harness_provider_fixture.ssl.SSLContext',
                            side_effect=AssertionError('no TLS material on invalid mailbox selector')):
                for options in invalid:
                    with self.subTest(options=list(options)), self.assertRaises(store.Refused):
                        with server(None, key.request, KEY, **options):
                            self.fail('invalid mailbox fixture opened')


if __name__ == '__main__':
    unittest.main()
