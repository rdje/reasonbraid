"""Diagnostic DATA grading/selector controls; no native or original-owner proof."""
import copy
import hashlib
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import probe_harness_mailbox_transport as probe
from test_harness_provider_response import process


def report_data():
    original = probe.sample_bytes()
    body = probe.full_response(probe.ANSWER)
    request = {'method':'POST', 'tls':'TLSv1.3', 'body_sha256':'a'*64,
        **{name:True for name in ('path_matches','host_matches','body_matches',
                                 'content_type_matches','authorization_matches')},
        'credential_in_body':False}
    return {'scope':probe.SCOPE, 'host_profile':'darwin-27.0.1-arm64',
        'http_requests':[request], 'input_bytes':len(original),
        'input_sha256':hashlib.sha256(original).hexdigest(), 'response_bytes':len(body),
        'response_sha256':hashlib.sha256(body).hexdigest(), 'request_sha256':'a'*64,
        'process':process(body+probe.FOOTER), 'native_children':3,
        **{name:True for name in ('validated_before_key_creation','raw_request_unchanged',
            'full_answer_matches','once_refusal','fixture_threads_consumed',
            'held_fd_numbers_closed_after_scopes','all_created_children_reaped',
            'all_created_child_pipes_closed','key_file_unchanged')},
        'closed_key':{'state':'closed'}, 'closed_stdin':{'state':'closed'},
        'private_cause_count':0, 'live_provider_calls':0, 'original_node_qualified':False,
        'production_transport_qualified':False, 'launch_qualified':False}


class MailboxTlsDiagnosticDataControls(unittest.TestCase):
    def test_closed_diagnostic_data_grades_without_becoming_native_or_node_evidence(self):
        data = report_data()
        self.assertTrue(probe.qualifies(data))
        self.assertFalse(data['original_node_qualified'])
        self.assertFalse(data['production_transport_qualified'])
        self.assertFalse(data['launch_qualified'])
        for invalid in (None, [], {}, True, 'private-marker', {'scope':probe.SCOPE}):
            self.assertFalse(probe.qualifies(invalid))

    def test_false_native_http_bounds_host_and_authority_claims_falsify_grade(self):
        data = report_data()
        changes = [('input_bytes', True), ('input_sha256','b'*64), ('response_bytes',1),
            ('response_sha256','b'*64), ('native_children',True), ('native_children',0),
            ('host_profile','darwin-27.999-arm64'), ('private_cause_count',1),
            ('live_provider_calls',True), ('original_node_qualified',True),
            ('production_transport_qualified',True), ('launch_qualified',True)]
        changes += [(name,False) for name in ('validated_before_key_creation','raw_request_unchanged',
            'full_answer_matches','once_refusal','fixture_threads_consumed',
            'held_fd_numbers_closed_after_scopes','all_created_children_reaped',
            'all_created_child_pipes_closed','key_file_unchanged')]
        for name, value in changes:
            with self.subTest(field=name):
                changed = copy.deepcopy(data); changed[name] = value
                self.assertFalse(probe.qualifies(changed))
        for name, value in (('direct_child_reaped',False), ('group_signals_confirmed',False),
                            ('child_exit',False), ('output_complete',False), ('output_observed_bytes',0)):
            changed = copy.deepcopy(data); changed['process'][name] = value
            self.assertFalse(probe.qualifies(changed))
        for name, value in (('tls','TLSv1.2'), ('body_sha256','b'*64),
                            ('body_matches',False), ('authorization_matches',False),
                            ('credential_in_body',True)):
            changed = copy.deepcopy(data); changed['http_requests'][0][name] = value
            self.assertFalse(probe.qualifies(changed))
        changed = copy.deepcopy(data); changed['http_requests'] *= 2
        self.assertFalse(probe.qualifies(changed))

    def test_cli_selector_refuses_before_native_measurement_or_material(self):
        completed = subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,
            '-B','scripts/probe_harness_mailbox_transport.py','--private-selector'],
            cwd=ROOT, capture_output=True, text=True, timeout=5)
        self.assertNotEqual(completed.returncode,0)
        self.assertEqual(completed.stdout,'')
        self.assertEqual(completed.stderr.strip(),'fixed mailbox TLS diagnostic accepts no selectors')


if __name__ == '__main__':
    unittest.main()
