"""Actual independent-node CLI controls against a bounded loopback peer.

The peer follows the published channel8/7 examples. It does not authenticate a
real server, fold work into PostgreSQL, contact a provider or qualify rollout.
"""

from contextlib import contextmanager
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest


ROOT = Path(__file__).resolve().parents[2]
NODE = ROOT / 'scripts/independent_node/node.py'


class IndependentNodeControls(unittest.TestCase):
    def setUp(self):
        parent = ROOT / 'target/independent-node-controls'
        parent.mkdir(parents=True, exist_ok=True)
        self.workspace = tempfile.TemporaryDirectory(dir=parent)
        self.addCleanup(self.workspace.cleanup)
        self.directory = Path(self.workspace.name)
        self.state_dir = self.directory / 'state'
        self.state_dir.mkdir()
        self.state_file = self.state_dir / 'state.json'
        key = self.directory / 'key.der'
        subprocess.run(['openssl', 'genpkey', '-algorithm', 'EC', '-pkeyopt',
                        'ec_paramgen_curve:P-256', '-outform', 'DER', '-out', str(key)],
                       check=True, capture_output=True, timeout=10)
        self.key = key.read_bytes()
        self.now = datetime.now(timezone.utc)
        self.expiry = (self.now + timedelta(minutes=10)).isoformat()
        self.events = []
        self.requests = []
        self.fail_event = False
        self.serves = {'min': 7, 'max': 8}
        self.known = []
        self.directives = []
        self.commands = []
        self.receipt_version = None

    def saved(self):
        return json.loads(self.state_file.read_text())

    def seed(self, version):
        entry = {'command_id': 'cmd_saved', 'state': 'pending', 'attempt': 'completed',
                 'event_id': 'evt_saved', 'payload': {'kind': 'work_result',
                 'command_id': 'cmd_saved', 'content': 'original answer'}}
        if version is not None:
            entry['channel_version'] = version
        state = {'cursor': 0, 'reported': [], 'cert_der': '00',
                 'cert_expires_at': self.expiry, 'operations': {'op_saved': entry}}
        self.state_file.write_text(json.dumps(state))
        (self.state_dir / 'key.der').write_bytes(self.key)
        return entry

    @contextmanager
    def peer(self):
        control = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_args):
                pass

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                control.requests.append((self.path, body))
                status = 200
                if self.path.endswith('/enroll'):
                    result = {'cert_der': '00', 'key_der': control.key.hex(),
                              'cert_expires_at': control.expiry}
                elif self.path.endswith('/handshake'):
                    result = {'fencing_token': 'test_fence', 'lease_epoch': 1,
                              'revocation_epochs': {'ten_test': 0}, 'replay': control.commands,
                              'known_events': control.known, 'directives': control.directives,
                              'server_time': control.now.isoformat()}
                    if control.serves is not None:
                        result['serves'] = control.serves
                elif self.path.endswith('/events'):
                    control.events.append((body, control.saved()))
                    if control.fail_event:
                        status = 503
                        result = {'code': 'unavailable', 'message': 'controlled lost receipt'}
                    else:
                        version = (control.receipt_version if control.receipt_version is not None
                                   else body['channel_version'])
                        result = {'channel_version': version, 'accepted': False}
                elif self.path.endswith('/ack'):
                    result = {'channel_version': body['channel_version']}
                else:
                    status = 400
                    result = {'code': 'invalid_command', 'message': 'unexpected test request'}
                encoded = json.dumps(result).encode()
                self.send_response(status)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(encoded)))
                self.end_headers()
                self.wfile.write(encoded)

        server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            yield f'http://127.0.0.1:{server.server_port}'
        finally:
            server.shutdown()
            server.server_close()
            thread.join(timeout=5)
            self.assertFalse(thread.is_alive())

    def run_node(self, server):
        return subprocess.run([sys.executable, '-B', str(NODE), '--server', server,
                               '--node-id', 'node_test', '--token-id', 'token_test',
                               '--token-nonce', 'nonce_test', '--host-claim', 'host_test',
                               '--state-dir', str(self.state_dir), '--reports', '1',
                               '--timeout', '3'], cwd=ROOT, capture_output=True,
                              text=True, timeout=10)

    def test_give_up_is_saved_before_send_and_replayed_without_a_new_event(self):
        self.commands = [{'command_id': 'cmd_refused', 'cursor': 1, 'tenant_id': 'ten_test',
                          'payload': {'kind': 'contribute'}, 'authz_ref': None}]
        self.fail_event = True
        with self.peer() as server:
            first = self.run_node(server)
            self.assertEqual(first.returncode, 3, first.stderr)
            pending = self.saved()['operations']
            self.assertEqual(len(pending), 1)
            op, entry = next(iter(pending.items()))
            self.assertEqual(entry['state'], 'pending')
            self.assertEqual(entry['channel_version'], 8)
            self.assertEqual(entry['payload']['kind'], 'work_dead_lettered')
            body, before_http = self.events[0]
            self.assertEqual(before_http['operations'][op], entry)
            self.assertEqual(body['channel_version'], 8)
            self.assertEqual(body['event_id'], entry['event_id'])
            self.fail_event = False
            second = self.run_node(server)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(len(self.events), 2)
        self.assertEqual(self.events[0][0], self.events[1][0])
        self.assertEqual(self.saved()['operations'][op]['state'], 'done')
        self.assertEqual(self.saved()['reported'], ['cmd_refused'])
        self.assertTrue(all(body['channel_version'] == 8 for _, body in self.requests))

    def test_saved_versions_replay_exactly_without_measured_usage(self):
        for version in (7, 8):
            with self.subTest(version=version):
                entry = self.seed(version)
                self.events.clear()
                with self.peer() as server:
                    result = self.run_node(server)
                self.assertEqual(result.returncode, 0, result.stderr)
                body, before_http = self.events[0]
                self.assertEqual(body['channel_version'], version)
                self.assertEqual(body['payload'], entry['payload'])
                self.assertNotIn('usage', body['payload'])
                self.assertEqual(body['operation_id'], 'op_saved')
                self.assertEqual(body['event_id'], 'evt_saved')
                self.assertEqual(before_http['operations']['op_saved'], entry)
                self.assertEqual(self.saved()['operations']['op_saved'], {**entry, 'state': 'done'})

    def test_current_answer_saves_version8_before_http(self):
        self.commands = [{
            'command_id': 'cmd_answer', 'cursor': 1, 'tenant_id': 'ten_test',
            'authz_ref': 'authz_test', 'revocation_epoch': 0,
            'decided_at': self.now.isoformat(),
            'payload': {'kind': 'contribute', 'command_id': 'cmd_answer',
                        'objective': 'bounded synthetic answer',
                        'reservation': {'expires_at': self.expiry}}}]
        with self.peer() as server:
            result = self.run_node(server)
        self.assertEqual(result.returncode, 0, result.stderr)
        body, before_http = self.events[0]
        entry = before_http['operations'][body['operation_id']]
        self.assertEqual(entry['state'], 'pending')
        self.assertEqual(entry['channel_version'], 8)
        self.assertEqual(body['channel_version'], 8)
        self.assertEqual(body['payload'], entry['payload'])
        self.assertEqual(body['payload']['kind'], 'work_result')
        self.assertNotIn('usage', body['payload'])
        self.assertEqual(self.saved()['reported'], ['cmd_answer'])

    def test_ambiguous_give_up_keeps_original_operation_and_first_event(self):
        self.seed(8)
        state = self.saved()
        entry = state['operations']['op_saved']
        for field in ('payload', 'event_id', 'channel_version'):
            entry.pop(field)
        entry.update(attempt='dispatched', attempt_id='patt_original')
        self.state_file.write_text(json.dumps(state))
        self.directives = [{'attempt_id': 'patt_original', 'action': 'needs_adjudication'}]
        self.fail_event = True
        with self.peer() as server:
            first = self.run_node(server)
            self.assertEqual(first.returncode, 3, first.stderr)
            frozen = self.saved()['operations']['op_saved']
            self.assertEqual(frozen['payload']['attempt_id'], 'patt_original')
            self.assertEqual(frozen['payload']['reason'], 'retry_requires_authorization')
            self.assertEqual(len(self.saved()['operations']), 1)
            self.fail_event = False
            second = self.run_node(server)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(len(self.events), 2)
        self.assertEqual(self.events[0][0], self.events[1][0])
        self.assertEqual(self.saved()['operations']['op_saved'], {**frozen, 'state': 'done'})
        self.assertEqual(self.saved()['reported'], ['cmd_saved'])

    def test_unknown_or_unavailable_version_stays_pending_before_events_http(self):
        cases = [(None, self.serves), (6, self.serves), (9, self.serves),
                 (7, {'min': 8, 'max': 8}), (7, None)]
        for version, serves in cases:
            with self.subTest(version=version, serves=serves):
                self.seed(version)
                before = self.state_file.read_bytes()
                self.serves = serves
                self.events.clear()
                with self.peer() as server:
                    result = self.run_node(server)
                self.assertEqual(result.returncode, 3, result.stderr)
                self.assertEqual(self.events, [])
                self.assertEqual(self.state_file.read_bytes(), before)

    def test_server_known_unknown_context_acknowledges_without_resend(self):
        self.seed(None)
        self.known = [{'operation_id': 'op_saved', 'event_id': 'evt_saved'}]
        with self.peer() as server:
            result = self.run_node(server)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.events, [])
        self.assertEqual(self.saved()['operations']['op_saved']['state'], 'done')
        self.assertNotIn('channel_version', self.saved()['operations']['op_saved'])

    def test_wrong_receipt_version_keeps_original_pending(self):
        entry = self.seed(8)
        self.receipt_version = 7
        with self.peer() as server:
            result = self.run_node(server)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(self.saved()['operations']['op_saved'], entry)


if __name__ == '__main__':
    unittest.main()
