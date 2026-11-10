"""Diagnostic grading/CLI controls; DATA tests produce no native qualification."""
import copy
import hashlib
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import probe_harness_mailbox_source_transport as probe
from test_harness_provider_response import process


def report_data():
    original = probe.sample_bytes()
    raw = probe.request_bytes(original)
    response = probe.full_response(probe.ANSWER)
    query = process(b'fixed query data')
    material = process(b'fixture material data')
    material.update(sample_count=1, process_start_token=1, cpu_guard_seconds=2,
        footprint_guard_bytes=128*1024*1024, interval_seconds=.02, cpu_observed_seconds=.01,
        footprint_max_observed_bytes=1024, elapsed_seconds=.02)
    digest = hashlib.sha256(raw).hexdigest()
    return {'scope':probe.SCOPE, 'case':'positive', 'host_profile':'darwin-27.2.1-arm64',
        **dict.fromkeys(probe.PARENT_FLAGS, True),
        'input_bytes':len(original), 'input_sha256':hashlib.sha256(original).hexdigest(),
        'request_bytes':len(raw), 'request_sha256':digest, 'parent_native_children':2,
        'native_children':4, 'source_exit':0, 'live_provider_calls':0, 'vm_starts':0,
        'closed_key':{'state':'closed'}, 'closed_stdin':{'state':'closed'},
        'original_node_qualified':False, 'production_transport_qualified':False, 'launch_qualified':False,
        'http_requests':[{'method':'POST', 'tls':'TLSv1.3', 'body_sha256':digest,
            'credential_in_body':False, **dict.fromkeys(('path_matches', 'host_matches',
                'body_matches', 'content_type_matches', 'authorization_matches'), True)}],
        'material':material, 'source':{'host_profile':'darwin-27.2.1-arm64',
            **dict.fromkeys(probe.SOURCE_FLAGS, True), 'request_bytes':len(raw), 'request_sha256':digest,
            'dispatch_refused':False, 'current_after_dispatch':True, 'diagnostic_error':False, 'refusal_error_kind':None,
            'raw_credential_in_capture':False, 'escaped_credential_in_capture':False,
            'cancellation_observed':False, 'parent_watch_reason':None,
            'response_bytes':len(response), 'response_sha256':hashlib.sha256(response).hexdigest(),
            'native_children':2, 'key_file_opens':0, 'private_cause_count':0,
            'process':process(response+probe.FOOTER), 'runtime_query':query}}


class IsolatedSourceDiagnosticControls(unittest.TestCase):
    def test_complete_diagnostic_data_with_explicit_authority_limits(self):
        report = report_data()
        self.assertTrue(probe.qualifies(report))
        for invalid in (None, [], {}, True, 'fixed-selector'):
            self.assertFalse(probe.qualifies(invalid))
        self.assertEqual((len(probe.sample_bytes()), len(probe.full_response(probe.ANSWER))),
                         (413136, 1181558))

    def test_each_observation_and_native_boundary_is_required(self):
        original = report_data()
        changes = [(name, False) for name in probe.PARENT_FLAGS]
        changes += [('input_bytes',True), ('input_sha256','b'*64), ('request_bytes',True),
            ('request_sha256','b'*64), ('parent_native_children',True), ('native_children',3),
            ('source_exit',True), ('live_provider_calls',True), ('vm_starts',1),
            ('host_profile','darwin-27.999-arm64'), ('original_node_qualified',True),
            ('production_transport_qualified',True), ('launch_qualified',True)]
        for name, invalid in changes:
            with self.subTest(parent=name):
                report = copy.deepcopy(original); report[name] = invalid
                self.assertFalse(probe.qualifies(report))
        changes = [(name, False) for name in probe.SOURCE_FLAGS]
        changes += [('response_bytes',1), ('response_sha256','b'*64), ('request_sha256','b'*64),
            ('request_bytes',True), ('native_children',True), ('key_file_opens',1),
            ('private_cause_count',1), ('host_profile','darwin-27.0.1-arm64'),
            ('dispatch_refused',True), ('current_after_dispatch',False), ('diagnostic_error',True),
            ('cancellation_observed',True), ('parent_watch_reason','parent_closed'),
            ('refusal_error_kind','Refused'), ('raw_credential_in_capture',True), ('escaped_credential_in_capture',True)]
        for name, invalid in changes:
            with self.subTest(source=name):
                report = copy.deepcopy(original); report['source'][name] = invalid
                self.assertFalse(probe.qualifies(report))
        for row in ('process','runtime_query'):
            for name, invalid in (('child_exit',True), ('direct_child_reaped',False),
                    ('group_signals_confirmed',False), ('output_complete',False), ('output_observed_bytes',0)):
                with self.subTest(row=row, field=name):
                    report = copy.deepcopy(original); report['source'][row][name] = invalid
                    self.assertFalse(probe.qualifies(report))
        for name, invalid in (('tls','TLSv1.2'), ('authorization_matches',False),
                ('credential_in_body',True), ('body_sha256','b'*64)):
            report = copy.deepcopy(original); report['http_requests'][0][name] = invalid
            self.assertFalse(probe.qualifies(report))
        report = copy.deepcopy(original); report['http_requests'] *= 2
        self.assertFalse(probe.qualifies(report))
        report = copy.deepcopy(original); report['material']['group_signals_confirmed'] = False
        self.assertFalse(probe.qualifies(report))

    def test_fixed_parent_and_child_refuse_selectors_before_material_or_native_work(self):
        for name, message in (
                ('probe_harness_mailbox_source_transport.py','fixed isolated-source TLS diagnostic accepts no selectors'),
                ('probe_harness_mailbox_source_child.py','fixed source diagnostic accepts no selectors')):
            with self.subTest(name=name):
                result = subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,
                    '-B','scripts/'+name,'--private-selector'], cwd=ROOT, capture_output=True,
                    text=True, timeout=5)
                self.assertNotEqual(result.returncode,0)
                self.assertEqual(result.stdout,'')
                self.assertEqual(result.stderr.strip(),message)


if __name__ == '__main__':
    unittest.main()
