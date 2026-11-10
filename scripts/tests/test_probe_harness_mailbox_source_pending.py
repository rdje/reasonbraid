"""Pending-cleanup diagnostic DATA/CLI controls; no native authority from rows."""
import copy
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import probe_harness_mailbox_source_pending as probe
from test_probe_harness_mailbox_source_transport import report_data as positive_data


def report_data():
    row = positive_data()
    row.pop('response_readback_matches')
    row.update(case='cleanup-pending', source_exit=1, response_not_created=True, handler_errors=0,
        diagnostic_qualified=False, parent_read_interruption_consumed=False)
    worker = row['source']
    for name in ('response_bytes','response_sha256','full_answer_matches'):
        worker.pop(name)
    worker.update(success=False, dispatch_refused=True, current_after_dispatch=False,
        cancellation_observed=True, pending_child_retained=True, retained_pending_child_reaped=True,
        refusal_error_kind='ExceptionGroup', private_cause_count=2)
    worker['process'].update(outcome='cleanup_unknown', child_exit=None, direct_child_reaped=False,
        group_signals_confirmed=False, sample_count=1, process_start_token=1, cpu_guard_seconds=2,
        footprint_guard_bytes=128*1024*1024, interval_seconds=.02, cpu_observed_seconds=.01,
        footprint_max_observed_bytes=1024, elapsed_seconds=.05)
    worker['cleanup_probe'] = {**dict.fromkeys(probe.PROBE_FLAGS, True),
        'original_pending_process':copy.deepcopy(worker['process']),
        'injected_refusals':1, 'native_recoveries':1, 'recovered_child_exit':0}
    return row


class SourcePendingCleanupControls(unittest.TestCase):
    def test_complete_closed_recovery_data_preserves_uncertain_row_without_authority(self):
        row = report_data()
        self.assertTrue(probe.qualifies(row))
        self.assertFalse(row['source']['process']['direct_child_reaped'])
        self.assertTrue(row['source']['cleanup_probe']['child_reaped_after_recovery'])
        for invalid in (None, [], {}, True, 'cleanup-pending'):
            self.assertFalse(probe.qualifies(invalid))

    def test_lost_original_owner_cause_inputs_or_relabelled_rows_refuse_grade(self):
        original = report_data()
        changes = [(name,False) for name in probe.PARENT_FLAGS]
        changes += [('source_exit',True), ('response_not_created',False), ('native_children',True),
            ('request_sha256','b'*64), ('host_profile','darwin-27.999-arm64'), ('launch_qualified',True)]
        for name, value in changes:
            with self.subTest(parent=name):
                row = copy.deepcopy(original); row[name] = value
                self.assertFalse(probe.qualifies(row))
        changes = [(name,False) for name in probe.SOURCE_FLAGS]
        changes += [('pending_child_retained',False), ('retained_pending_child_reaped',False),
            ('success',True), ('current_after_dispatch',True), ('cancellation_observed',False),
            ('diagnostic_error',True), ('refusal_error_kind','Refused'), ('private_cause_count',True),
            ('key_file_opens',1), ('response_bytes',1)]
        for name, value in changes:
            with self.subTest(source=name):
                row = copy.deepcopy(original); row['source'][name] = value
                self.assertFalse(probe.qualifies(row))
        for name in probe.PROBE_FLAGS:
            row = copy.deepcopy(original); row['source']['cleanup_probe'][name] = False
            self.assertFalse(probe.qualifies(row))
        for name, value in (('outcome','completed'), ('child_exit',0), ('direct_child_reaped',True),
                ('group_signals_confirmed',True), ('output_complete',False), ('final_cpu_observed',False),
                ('sample_count',0), ('cpu_guard_seconds',3), ('cpu_observed_seconds',float('nan'))):
            row = copy.deepcopy(original); row['source']['process'][name] = value
            row['source']['cleanup_probe']['original_pending_process'][name] = value
            self.assertFalse(probe.qualifies(row))
        row = copy.deepcopy(original)
        row['source']['cleanup_probe']['original_pending_process']['sample_count'] = True
        self.assertFalse(probe.qualifies(row))
        for name, value in (('injected_refusals',True), ('native_recoveries',2), ('recovered_child_exit',True)):
            row = copy.deepcopy(original); row['source']['cleanup_probe'][name] = value
            self.assertFalse(probe.qualifies(row))

    def test_fixed_parent_and_child_refuse_selectors_before_native_work(self):
        for name, message in (
                ('probe_harness_mailbox_source_pending.py','fixed isolated-source pending-cleanup diagnostic accepts no selectors'),
                ('probe_harness_mailbox_source_pending_child.py','fixed source pending-cleanup diagnostic accepts no selectors')):
            result = subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,
                '-B','scripts/'+name,'--private-selector'], cwd=ROOT, capture_output=True,
                text=True, timeout=5)
            self.assertNotEqual(result.returncode,0)
            self.assertEqual(result.stdout,'')
            self.assertEqual(result.stderr.strip(),message)


if __name__ == '__main__':
    unittest.main()
