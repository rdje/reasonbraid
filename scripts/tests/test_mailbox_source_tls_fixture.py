"""Transport controls for mailbox_source_tls_fixture.py/mailbox_ordered_tls_fixture.py."""
import hashlib
import json
import os
from pathlib import Path
import select
import socket
import ssl
import subprocess
import sys
import tempfile
import time
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_monitored_worker as monitor
from project_env import local_directory

ROOT = Path(__file__).resolve().parents[2]
KEY = 'synthetic-mailbox-only'
SCRIPT = 'scripts/tests/mailbox_source_tls_fixture.py'


class MailboxSourceTlsFixtureTests(unittest.TestCase):
    def setUp(self):
        base = local_directory(ROOT, 'target/mailbox-tls-fixture-controls')
        if os.environ.get('REASONBRAID_RETAIN_TLS_FIXTURE_CONTROLS') == '1':
            self.work = Path(tempfile.mkdtemp(prefix='retained-', dir=base))
            print('mailbox TLS fixture retained: '+str(self.work.relative_to(ROOT)), flush=True)
        else:
            self.scratch = tempfile.TemporaryDirectory(dir=base)
            self.addCleanup(self.scratch.cleanup)
            self.work = Path(self.scratch.name)
        self.relative = str(self.work.relative_to(ROOT))
        self.lookup = self.work / 'lookup'
        self.lookup.mkdir(mode=0o700)
        self.child = None
        self.pending = bytearray()
        self.stderr = (self.work / 'stderr.log').open('wb')
        self.addCleanup(self.stderr.close)
        self.addCleanup(self.cleanup_child)

    def start(self, *, prefix=True, response_kind=None):
        lookup = ['-X', 'pycache_prefix='+str(self.lookup)] if prefix else []
        response = [] if response_kind is None else [response_kind]
        self.child = subprocess.Popen(
            [sys.executable, '-I', '-B', '-S', *lookup, SCRIPT, self.relative, *response],
            cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=self.stderr, bufsize=0)
        return self.read()

    def start_native(self, *, response_kind=None):
        if not monitor.supported_host():
            self.skipTest('TLS material requires a qualified monitored worker host')
        return self.start(response_kind=response_kind)

    def read(self, timeout=15):
        cut = time.monotonic() + timeout
        while b'\n' not in self.pending:
            remaining = cut - time.monotonic()
            self.assertGreater(remaining, 0, 'bounded original fixture reply')
            ready, _, _ = select.select([self.child.stdout], [], [], remaining)
            self.assertTrue(ready, 'original fixture reply timed out')
            piece = os.read(self.child.stdout.fileno(), 4096)
            self.assertTrue(piece, 'original fixture closed before reply')
            self.pending.extend(piece)
            self.assertLessEqual(len(self.pending), 65536)
        line, _, remainder = self.pending.partition(b'\n')
        self.pending = bytearray(remainder)
        self.assertNotIn(KEY.encode(), line)
        return json.loads(line)

    def arm(self, body):
        expected = self.work / 'expected-request.json'
        expected.write_bytes(body)
        expected.chmod(0o600)
        self.child.stdin.write(b'A')
        return self.read()

    def eof(self):
        self.child.stdin.close()
        self.child.stdin = None

    def wait(self, expected=0):
        self.assertEqual(self.child.wait(timeout=15), expected)
        self.assertEqual(list(self.lookup.iterdir()), [])

    def cleanup_child(self):
        if self.child is None:
            return
        if self.child.stdin is not None:
            try:
                self.eof()
            except BrokenPipeError:
                self.child.stdin = None
        try:
            self.child.communicate(timeout=15)
        except subprocess.TimeoutExpired:
            self.child.kill()
            self.child.communicate(timeout=15)
            self.fail('original fixture required forced cleanup')

    def tls_post(self, ready, body):
        context = ssl.create_default_context(cafile=ROOT / ready['certificate'])
        context.minimum_version = context.maximum_version = ssl.TLSVersion.TLSv1_3
        connection = context.wrap_socket(
            socket.create_connection(('127.0.0.1', ready['port']), timeout=2),
            server_hostname='provider.example.invalid')
        self.addCleanup(connection.close)
        headers = ('POST /v1/responses HTTP/1.1\r\nHost: provider.example.invalid\r\n'
                   'Content-Type: application/json\r\nAuthorization: Bearer '+KEY+
                   '\r\nContent-Length: '+str(len(body))+'\r\nConnection: close\r\n\r\n')
        connection.sendall(headers.encode()+body)
        return connection

    def assert_closed_port(self, port):
        with self.assertRaises(ConnectionRefusedError):
            with socket.create_connection(('127.0.0.1', port), timeout=1):
                pass

    def arm_ordered(self, sequence, body):
        expected = self.work / f'expected-request-{sequence}.json'
        expected.write_bytes(body)
        expected.chmod(0o600)
        self.child.stdin.write(b'A')
        self.assertEqual(self.read(), {'phase': 'armed', 'sequence': sequence})

    def read_response(self, connection):
        response = bytearray()
        while True:
            piece = connection.recv(16384)
            if not piece:
                return bytes(response).split(b'\r\n\r\n', 1)[1]
            response.extend(piece)
            self.assertLessEqual(len(response), 2 * 1024 * 1024 + 4096)

    def first_ordered_response(self, ready):
        body = b'{"tools":[{"type":"function","name":"exec_command"}]}'
        self.arm_ordered(1, body)
        connection = self.tls_post(ready, body)
        self.assertEqual(self.read(), {'phase': 'post_arrived', 'sequence': 1})
        connection.settimeout(.05)
        with self.assertRaises(TimeoutError):
            connection.recv(1)
        connection.settimeout(2)
        self.child.stdin.write(b'R')
        self.assertEqual(self.read(), {'phase': 'released', 'sequence': 1})
        packet = self.read_response(connection)
        self.assertEqual(packet, (self.work / 'fixture-response-1.raw').read_bytes())
        return packet

    def test_ordered_two_posts_have_separate_holds_bound_tool_history_and_complete_cleanup(self):
        from probe_harness_action_fixture import function_stream
        packet = self.complete_ordered_exchange('ordered-two')
        self.assertEqual(packet, function_stream('printf reasonbraid-ordered-call'))

    def test_ordered_absent_first_usage_preserves_tool_events_and_known_final_response(self):
        from probe_harness_action_fixture import function_stream
        packet = self.complete_ordered_exchange('ordered-two-usage-absent')
        events = [json.loads(line[6:]) for line in packet.decode().splitlines()
                  if line.startswith('data: ')]
        original = [json.loads(line[6:]) for line in
                    function_stream('printf reasonbraid-ordered-call').decode().splitlines()
                    if line.startswith('data: ')]
        self.assertEqual(len(events), 6)
        for actual, expected in zip(events, original):
            if 'response' in expected:
                self.assertNotIn('usage', actual['response'])
                expected['response'].pop('usage')
            self.assertEqual(actual, expected)

    def complete_ordered_exchange(self, response_kind):
        from probe_harness_action_fixture import CALL_ID
        from probe_harness_provider_fixture import mailbox_ceiling_response
        ready = self.start_native(response_kind=response_kind)
        first = self.first_ordered_response(ready)
        arguments = json.dumps({'cmd': 'printf reasonbraid-ordered-call',
                                'yield_time_ms': 1000, 'max_output_tokens': 2048})
        body = json.dumps({'input': [
            {'type': 'function_call', 'call_id': CALL_ID, 'name': 'exec_command', 'arguments': arguments},
            {'type': 'function_call_output', 'call_id': CALL_ID, 'output': 'reasonbraid-ordered-call'},
        ]}).encode()
        self.arm_ordered(2, body)
        connection = self.tls_post(ready, body)
        self.assertEqual(self.read(), {'phase': 'post_arrived', 'sequence': 2})
        connection.settimeout(.05)
        with self.assertRaises(TimeoutError):
            connection.recv(1)
        connection.settimeout(2)
        self.eof()
        self.assertEqual(self.read_response(connection), mailbox_ceiling_response())
        stopped = self.read()
        self.wait()
        self.assertEqual(stopped['phase'], 'stopped')
        state = stopped['state']
        self.assertEqual([row['sequence'] for row in state['requests']], [1, 2])
        self.assertNotEqual(state['requests'][0]['body_sha256'], state['requests'][1]['body_sha256'])
        self.assertTrue(all(row['body_matches'] and row['history_matches'] for row in state['requests']))
        self.assertEqual(state['responses_written'], 2)
        self.assertEqual(state['handler_errors'], 0)
        self.assertTrue(state['threads_consumed'] and state['lookup_empty'])
        self.assertFalse(state['response_hold_timed_out'])
        self.assert_closed_port(ready['port'])
        return first

    def test_ordered_eof_after_first_response_consumes_listener_without_a_second_post(self):
        ready = self.start_native(response_kind='ordered-two')
        self.first_ordered_response(ready)
        self.eof()
        stopped = self.read(timeout=2)
        self.wait()
        self.assertEqual(stopped['state']['responses_written'], 1)
        self.assertEqual(len(stopped['state']['requests']), 1)
        self.assertTrue(stopped['state']['threads_consumed'])
        self.assertFalse((self.work / 'expected-request-2.json').exists())
        self.assert_closed_port(ready['port'])

    def test_ordered_second_post_requires_actual_bound_tool_output_and_drains_on_refusal(self):
        ready = self.start_native(response_kind='ordered-two')
        self.first_ordered_response(ready)
        body = b'{"input":[{"role":"user","content":"reasonbraid-ordered-call"}]}'
        self.arm_ordered(2, body)
        connection = self.tls_post(ready, body)
        self.assertEqual(self.read()['phase'], 'refused')
        self.read_response(connection)
        self.wait(expected=1)
        state = json.loads((self.work / 'tls-state.json').read_text())
        self.assertTrue(state['requests'][1]['body_matches'])
        self.assertFalse(state['requests'][1]['history_matches'])
        self.assertTrue(state['threads_consumed'] and state['lookup_empty'])
        self.assert_closed_port(ready['port'])

    def test_full_body_tls_is_held_until_eof_and_all_native_owners_finish(self):
        ready = self.start_native()
        self.assertEqual(ready['phase'], 'ready')
        certificate = ROOT / ready['certificate']
        self.assertEqual(certificate.stat().st_mode & 0o777, 0o600)
        self.assertFalse((self.work / 'expected-request.json').exists())
        self.assertFalse((self.work / 'credentials').exists(), 'fixture must not read the selected provider key')
        body = json.dumps({'fixture_body': '\x01'*65536}, separators=(',', ':')).encode()
        self.assertEqual(self.arm(body), {'phase': 'armed'})
        connection = self.tls_post(ready, body)
        self.assertEqual(self.read(), {'phase': 'post_arrived'})
        connection.settimeout(.05)
        with self.assertRaises(TimeoutError):
            connection.recv(1)
        connection.settimeout(2)
        self.eof()
        stopped = self.read()
        self.wait()
        self.assertEqual(stopped['phase'], 'stopped')
        state = stopped['state']
        self.assertEqual(state['expected_bytes'], len(body))
        self.assertEqual(state['expected_sha256'], hashlib.sha256(body).hexdigest())
        self.assertEqual(state['requests'][0]['body_sha256'], state['expected_sha256'])
        self.assertEqual(state['requests'][0]['tls'], 'TLSv1.3')
        self.assertEqual(state['handler_errors'], 0)
        self.assertEqual(state['responses_written'], 1)
        for name in ('threads_consumed', 'lookup_empty', 'response_hold_observed', 'response_hold_released'):
            self.assertIs(state[name], True)
        self.assertFalse(state['response_hold_timed_out'])
        self.assertEqual(json.loads((self.work / 'tls-state.json').read_text()), state)
        self.assert_closed_port(ready['port'])

    def test_fixed_full_utf8_answer_packet_crosses_actual_held_tls_and_matches_saved_bytes(self):
        from probe_harness_provider_fixture import MAILBOX_CEILING_ANSWER, mailbox_ceiling_response
        ready = self.start_native(response_kind='mailbox-ceiling')
        self.assertEqual(ready['phase'], 'ready')
        body = b'{"fixture":"full-answer-only"}'
        self.assertEqual(self.arm(body), {'phase':'armed'})
        connection = self.tls_post(ready, body)
        self.assertEqual(self.read(), {'phase':'post_arrived'})
        self.eof()
        response = bytearray()
        while True:
            piece = connection.recv(16384)
            if not piece:
                break
            response.extend(piece)
            self.assertLessEqual(len(response), 2*1024*1024+4096)
        stopped = self.read()
        self.wait()
        packet = bytes(response).split(b'\r\n\r\n', 1)[1]
        self.assertEqual(packet, mailbox_ceiling_response())
        self.assertEqual((self.work/'fixture-response.raw').read_bytes(), packet)
        state = stopped['state']
        self.assertEqual(state['response_bytes'], len(packet))
        self.assertEqual(state['response_sha256'], hashlib.sha256(packet).hexdigest())
        self.assertEqual(state['responses_written'], 1)
        self.assertTrue(state['threads_consumed'] and state['lookup_empty'])
        events = [json.loads(line[6:]) for line in packet.decode().splitlines() if line.startswith('data: ')]
        self.assertEqual(events[-1]['response']['output'][0]['content'][0]['text'], MAILBOX_CEILING_ANSWER)
        self.assertEqual(len(MAILBOX_CEILING_ANSWER.encode()), 65536)
        self.assert_closed_port(ready['port'])

    def assert_usage_packet(self, case, expected, *, total=73):
        from probe_harness_provider_fixture import mailbox_usage_response
        ready = self.start_native(response_kind='usage-'+case)
        self.assertEqual(ready['phase'], 'ready')
        body = b'{"fixture":"usage-only"}'
        self.assertEqual(self.arm(body), {'phase': 'armed'})
        connection = self.tls_post(ready, body)
        self.assertEqual(self.read(), {'phase': 'post_arrived'})
        self.eof()
        response = bytearray()
        while piece := connection.recv(16384):
            response.extend(piece)
            self.assertLessEqual(len(response), 2*1024*1024+4096)
        stopped = self.read()
        self.wait()
        packet = bytes(response).split(b'\r\n\r\n', 1)[1]
        self.assertEqual(packet, mailbox_usage_response(case))
        self.assertEqual((self.work/'fixture-response.raw').read_bytes(), packet)
        state = stopped['state']
        self.assertEqual(state['response_sha256'], hashlib.sha256(packet).hexdigest())
        self.assertEqual(state['response_bytes'], len(packet))
        self.assertEqual(state['responses_written'], 1)
        self.assertTrue(state['threads_consumed'] and state['lookup_empty'])
        events = [json.loads(line[6:]) for line in packet.decode().splitlines()
                  if line.startswith('data: ')]
        usage = events[-1]['response'].get('usage', {})
        self.assertEqual([usage.get(k) for k in ('input_tokens', 'output_tokens')], expected)
        if total is None:
            self.assertTrue(all('usage' not in event['response'] for event in events
                                if 'response' in event))
        else:
            self.assertEqual(usage['total_tokens'], total)
        self.assert_closed_port(ready['port'])

    def test_unknown_token_dimensions_cross_actual_tls_without_inferred_zero(self):
        self.assert_usage_packet('unknown', [None, None])

    def test_absent_usage_crosses_actual_tls_without_fabricated_object_or_counts(self):
        self.assert_usage_packet('absent', [None, None], total=None)

    def test_reported_zero_token_dimensions_cross_actual_tls_unchanged(self):
        self.assert_usage_packet('zero', [0, 0])

    def test_input_over_bound_count_crosses_actual_tls_without_clamping(self):
        self.assert_usage_packet('over-input', [11, 1], total=12)

    def test_output_over_bound_count_crosses_actual_tls_without_clamping(self):
        self.assert_usage_packet('over-output', [1, 2049], total=2050)

    def test_unknown_response_selector_refuses_before_material_or_listener(self):
        self.assertEqual(self.start(response_kind='caller-selected')['phase'], 'refused')
        self.wait(expected=1)
        self.assertFalse((self.work/'fixture-tls').exists())
        self.assertFalse((self.work/'fixture-response.raw').exists())

    def test_eof_before_arm_joins_listener_without_any_expected_request(self):
        ready = self.start_native()
        self.eof()
        stopped = self.read(timeout=2)
        self.wait()
        self.assertEqual(stopped['state']['requests'], [])
        self.assertEqual(stopped['state']['expected_bytes'], 0)
        self.assertTrue(stopped['state']['threads_consumed'])
        self.assert_closed_port(ready['port'])

    def test_eof_during_armed_arrival_wait_joins_without_a_post(self):
        ready = self.start_native()
        self.assertEqual(self.arm(b'{}'), {'phase': 'armed'})
        self.eof()
        stopped = self.read(timeout=2)
        self.wait()
        self.assertEqual(stopped['state']['requests'], [])
        self.assertEqual(stopped['state']['expected_bytes'], 2)
        self.assert_closed_port(ready['port'])

    def test_wrong_arm_refuses_and_still_joins_server(self):
        ready = self.start_native()
        self.child.stdin.write(b'B')
        self.assertEqual(self.read()['phase'], 'refused')
        self.wait(expected=1)
        state = json.loads((self.work / 'tls-state.json').read_text())
        self.assertTrue(state['threads_consumed'])
        self.assertEqual(state['requests'], [])
        self.assert_closed_port(ready['port'])

    def test_mismatched_actual_body_refuses_and_retains_sanitized_observation(self):
        ready = self.start_native()
        self.assertEqual(self.arm(b'{"expected":true}'), {'phase': 'armed'})
        self.tls_post(ready, b'{"different":true}')
        self.assertEqual(self.read()['phase'], 'refused')
        self.wait(expected=1)
        state = json.loads((self.work / 'tls-state.json').read_text())
        self.assertFalse(state['requests'][0]['body_matches'])
        self.assertTrue(state['threads_consumed'])
        self.assert_closed_port(ready['port'])

    def test_missing_or_nonempty_lookup_refuses_before_project_setup(self):
        self.assertEqual(self.start(prefix=False)['phase'], 'refused')
        self.wait(expected=1)
        self.assertFalse((self.work / 'fixture-tls').exists())
        self.child.stdout.close()
        self.child.stdin.close()
        self.child = None
        (self.lookup / 'unadopted.pyc').write_bytes(b'old')
        self.assertEqual(self.start()['phase'], 'refused')
        self.assertEqual(self.child.wait(timeout=10), 1)
        self.assertFalse((self.work / 'fixture-tls').exists())
        self.assertEqual((self.lookup / 'unadopted.pyc').read_bytes(), b'old')


if __name__ == '__main__':
    unittest.main()
