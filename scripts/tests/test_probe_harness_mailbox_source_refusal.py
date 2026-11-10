"""Closed refusal diagnostic DATA/selector grading, not native proof."""
import copy
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import probe_harness_mailbox_source_refusal as probe
from test_probe_harness_mailbox_source_transport import report_data as positive_data
from test_harness_provider_response import process


def case_data(case):
    row = positive_data()
    source = row['source']
    row.update(case=case, source_exit=1, response_not_created=True, handler_errors=0,
        diagnostic_qualified=False, native_children=5 if case == 'wrong-trust' else 4,
        parent_native_children=3 if case == 'wrong-trust' else 2)
    row.pop('response_readback_matches')
    source.update(success=False, dispatch_refused=True, refusal_error_kind='Refused', private_cause_count=1)
    source.update(raw_credential_in_capture=case == 'raw-key',
                  escaped_credential_in_capture=case in ('escaped-value','escaped-key'))
    for name in ('response_bytes', 'response_sha256', 'full_answer_matches'):
        source.pop(name)
    if case in ('wrong-trust', 'tls12-only'):
        row['http_requests'] = []
        source['process'] = {**row['material'], 'outcome':'child_failed',
            'child_exit':60 if case == 'wrong-trust' else 35}
        if case == 'wrong-trust':
            row['alternative_tls_material'] = copy.deepcopy(row['material'])
    else:
        count = len(probe.positive.response_case(case, 'synthetic-'+'0'*32)[2])+len(probe.positive.FOOTER)
        row['expected_native_output_bytes'] = count
        source['process'] = process(b'x'*count)
    return row


def report_data():
    return {'scope':probe.SCOPE, 'positive':positive_data(),
        'cases':{case:case_data(case) for case in probe.CASES},
        'live_provider_calls':0, 'vm_starts':0, 'original_node_qualified':False,
        'production_transport_qualified':False, 'launch_qualified':False}


class IsolatedSourceRefusalControls(unittest.TestCase):
    def test_complete_closed_cases_and_positive_are_required_without_authority(self):
        report = report_data()
        self.assertTrue(probe.qualifies(report))
        for invalid in (None, [], {}, True, 'raw-key'):
            self.assertFalse(probe.qualifies(invalid))
        for case in probe.CASES:
            self.assertTrue(probe.case_qualifies(case, report['cases'][case]))
            changed = copy.deepcopy(report); changed['cases'].pop(case)
            self.assertFalse(probe.qualifies(changed))
        changed = copy.deepcopy(report); changed['cases']['foreign'] = case_data('raw-key')
        self.assertFalse(probe.qualifies(changed))
        changed = copy.deepcopy(report); changed['positive']['source']['success'] = False
        self.assertFalse(probe.qualifies(changed))
        for field, value in (('live_provider_calls',True), ('vm_starts',1),
                ('original_node_qualified',True), ('production_transport_qualified',True), ('launch_qualified',True)):
            changed = copy.deepcopy(report); changed[field] = value
            self.assertFalse(probe.qualifies(changed))

    def test_native_refusal_cleanup_no_response_once_and_http_observations_cannot_be_promoted(self):
        for case in probe.CASES:
            original = case_data(case)
            changes = [(name, False) for name in probe.PARENT_FLAGS]
            changes += [('source_exit',True), ('response_not_created',False), ('native_children',True),
                ('request_sha256','b'*64), ('input_bytes',True), ('host_profile','darwin-27.999-arm64'),
                ('handler_errors',1), ('diagnostic_qualified',True)]
            for name, value in changes:
                with self.subTest(case=case, parent=name):
                    changed = copy.deepcopy(original); changed[name] = value
                    self.assertFalse(probe.case_qualifies(case, changed))
            changes = [(name, False) for name in probe.SOURCE_FLAGS]
            changes += [('dispatch_refused',False), ('success',True), ('current_after_dispatch',False),
                ('cancellation_observed',True), ('parent_watch_reason','parent_closed'),
                ('diagnostic_error',True), ('refusal_error_kind','RuntimeError'), ('key_file_opens',1),
                ('native_children',True), ('private_cause_count',True), ('request_bytes',True),
                ('request_sha256','b'*64), ('response_bytes',1)]
            changes += [(name, not original['source'][name]) for name in
                ('raw_credential_in_capture', 'escaped_credential_in_capture')]
            for name, value in changes:
                with self.subTest(case=case, source=name):
                    changed = copy.deepcopy(original); changed['source'][name] = value
                    self.assertFalse(probe.case_qualifies(case, changed))
            for name, value in (('direct_child_reaped',False), ('group_signals_confirmed',False),
                    ('child_exit',True), ('output_complete',False)):
                changed = copy.deepcopy(original); changed['source']['process'][name] = value
                self.assertFalse(probe.case_qualifies(case, changed))
            changed = copy.deepcopy(original)
            if case in ('wrong-trust','tls12-only'):
                changed['http_requests'] = [{'method':'POST'}]
            else:
                changed['http_requests'][0]['authorization_matches'] = False
            self.assertFalse(probe.case_qualifies(case, changed))
        changed = case_data('wrong-trust'); changed['alternative_tls_material']['child_exit'] = 60
        self.assertFalse(probe.case_qualifies('wrong-trust', changed))
        changed = case_data('tls12-only'); changed['source']['process']['child_exit'] = 60
        self.assertFalse(probe.case_qualifies('tls12-only', changed))
        changed = case_data('raw-key'); changed['expected_native_output_bytes'] += 1
        self.assertFalse(probe.case_qualifies('raw-key', changed))

    def test_fixed_suite_cli_refuses_selectors_before_material_or_native_work(self):
        result = subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,
            '-B','scripts/probe_harness_mailbox_source_refusal.py','--private-selector'],
            cwd=ROOT, capture_output=True, text=True, timeout=5)
        self.assertNotEqual(result.returncode,0)
        self.assertEqual(result.stdout,'')
        self.assertEqual(result.stderr.strip(),'fixed isolated-source refusal diagnostic accepts no selectors')


if __name__ == '__main__':
    unittest.main()
