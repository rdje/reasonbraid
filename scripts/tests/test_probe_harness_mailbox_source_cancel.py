"""Cancellation DATA/ownership controls; actual TLS remains a separate run."""
import copy
import errno
import os
from pathlib import Path
import signal
import subprocess
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import probe_harness_mailbox_source_cancel as probe
from test_probe_harness_mailbox_source_transport import report_data as positive_data
from test_harness_provider_response import process


def case_data(case):
    row = positive_data()
    row.pop('response_readback_matches')
    row.update(case=case, source_exit=1, response_not_created=True, handler_errors=0,
        diagnostic_qualified=False, response_hold_observed=True, response_hold_released=True,
        response_hold_timed_out=False, parent_read_interruption_consumed=case == 'parent-read-failure')
    if case == 'parent-read-failure':
        row['parent_first_failure_preserved'] = True
    worker = row['source']
    for name in ('response_bytes','response_sha256','full_answer_matches'):
        worker.pop(name)
    worker.update(success=False, dispatch_refused=True, current_after_dispatch=False,
        cancellation_observed=True, parent_watch_reason='parent_closed', native_active_at_cancel=True,
        source_inputs_held_at_cancel=True, root_finish_pending_at_cancel=True,
        refusal_error_kind='Refused', private_cause_count=1)
    worker['process'] = {**process(b''), 'outcome':'cancelled', 'child_exit':-signal.SIGTERM,
        'output_complete':False, 'final_cpu_observed':False, 'sample_count':1,
        'process_start_token':1, 'cpu_guard_seconds':2, 'footprint_guard_bytes':128*1024*1024,
        'interval_seconds':.02, 'cpu_observed_seconds':.01,
        'footprint_max_observed_bytes':1024, 'elapsed_seconds':.05}
    return row


def report_data():
    return {'scope':probe.SCOPE, 'cases':{case:case_data(case) for case in probe.CASES},
        'live_provider_calls':0, 'vm_starts':0, 'original_node_qualified':False,
        'production_transport_qualified':False, 'launch_qualified':False}


class SourceCancellationDataControls(unittest.TestCase):
    def test_complete_closed_cancellation_cases_have_no_native_or_node_authority(self):
        self.assertTrue(probe.qualifies(report_data()))
        for invalid in (None, [], {}, True, 'cancelled'):
            self.assertFalse(probe.qualifies(invalid))
        for case in probe.CASES:
            report = report_data(); report['cases'].pop(case)
            self.assertFalse(probe.qualifies(report))
        report = report_data(); report['cases']['extra'] = case_data('cancelled')
        self.assertFalse(probe.qualifies(report))

    def test_current_success_lost_custody_unjoined_or_unobserved_cancel_cannot_grade(self):
        for case in probe.CASES:
            original = case_data(case)
            changes = [(name,False) for name in probe.PARENT_FLAGS]
            changes += [('response_not_created',False), ('source_exit',True), ('response_hold_observed',False),
                ('response_hold_released',False), ('response_hold_timed_out',True), ('native_children',True),
                ('request_sha256','b'*64), ('live_provider_calls',True), ('launch_qualified',True)]
            for name, value in changes:
                with self.subTest(case=case, parent=name):
                    row = copy.deepcopy(original); row[name] = value
                    self.assertFalse(probe.case_qualifies(case, row))
            changes = [(name,False) for name in probe.SOURCE_FLAGS]
            changes += [(name,False) for name in ('dispatch_refused','cancellation_observed',
                'native_active_at_cancel','source_inputs_held_at_cancel','root_finish_pending_at_cancel')]
            changes += [('current_after_dispatch',True), ('success',True), ('parent_watch_reason','deadline'),
                ('diagnostic_error',True), ('private_cause_count',True), ('key_file_opens',1), ('response_bytes',1)]
            for name, value in changes:
                with self.subTest(case=case, source=name):
                    row = copy.deepcopy(original); row['source'][name] = value
                    self.assertFalse(probe.case_qualifies(case, row))
            for name, value in (('outcome','completed'), ('child_exit',True), ('child_exit',0),
                    ('direct_child_reaped',False), ('group_signals_confirmed',False),
                    ('output_complete',True), ('final_cpu_observed',True), ('output_observed_bytes',1),
                    ('cpu_guard_seconds',3), ('footprint_guard_bytes',True), ('sample_count',0),
                    ('process_start_token',True), ('cpu_observed_seconds',float('nan')),
                    ('elapsed_seconds',float('inf')), ('footprint_max_observed_bytes',True)):
                row = copy.deepcopy(original); row['source']['process'][name] = value
                self.assertFalse(probe.case_qualifies(case, row))
            row = copy.deepcopy(original); row['http_requests'][0]['authorization_matches'] = False
            self.assertFalse(probe.case_qualifies(case, row))
        row = case_data('parent-read-failure'); row['parent_first_failure_preserved'] = False
        self.assertFalse(probe.case_qualifies('parent-read-failure', row))

    def test_fixed_cli_refuses_selectors_before_material_or_native_work(self):
        result = subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,
            '-B','scripts/probe_harness_mailbox_source_cancel.py','--private-selector'],
            cwd=ROOT, capture_output=True, text=True, timeout=5)
        self.assertNotEqual(result.returncode,0)
        self.assertEqual(result.stdout,'')
        self.assertEqual(result.stderr.strip(),'fixed isolated-source cancellation diagnostic accepts no selectors')


class ParentSourceCleanupControls(unittest.TestCase):
    def test_source_group_signals_follow_observed_exit(self):
        class Child:
            returncode = None
        child, observations, signals = Child(), [], []
        def exited(actual):
            self.assertIs(actual, child)
            observations.append(len(observations) >= 2)
            return observations[-1]
        def reaped(actual):
            self.assertTrue(observations[-1])
            signals.append(True); actual.returncode = 0
        with patch.object(probe.source.owned, 'exited_unreaped', side_effect=exited), \
                patch.object(probe.source.owned, 'kill_and_reap', side_effect=reaped), \
                patch.object(probe.source.time, 'sleep'):
            probe.source._finish_child(child)
        self.assertEqual(observations, [False,False,True])
        self.assertEqual(signals,[True])

    def test_interrupted_source_wait_retains_first_cause_until_consumed(self):
        class Child:
            returncode = None
        child, seen = Child(), []
        first = KeyboardInterrupt('controlled source wait interruption')
        def exited(actual):
            seen.append(True)
            return len(seen) >= 2
        def reap(actual): actual.returncode = 0
        with patch.object(probe.source.owned, 'exited_unreaped', side_effect=exited), \
                patch.object(probe.source.owned, 'kill_and_reap', side_effect=reap), \
                patch.object(probe.source.time, 'sleep', side_effect=[first,None]), \
                self.assertRaises(BaseExceptionGroup) as caught:
            probe.source._finish_child(child)
        self.assertEqual(child.returncode,0)
        self.assertIs(caught.exception.exceptions[0], first)

    def test_closed_pipe_owner_never_closes_reused_canary_number(self):
        self._pipe_reuse(uncertain=False)

    def test_uncertain_pipe_close_is_sticky_and_never_retries_reused_number(self):
        self._pipe_reuse(uncertain=True)

    def _pipe_reuse(self, *, uncertain):
        read, write = os.pipe()
        end, first = probe.source._PipeEnd(read), OSError(errno.EIO,'controlled close uncertainty')
        owned = {write}
        try:
            if uncertain:
                native = os.close
                def close(actual):
                    native(actual)
                    raise first
                with patch.object(probe.source.os, 'close', side_effect=close), self.assertRaises(OSError):
                    end.close()
            else:
                end.close()
            self.assertEqual(end.fd,-1)
            canary_read, canary_write = os.pipe()
            owned.update((canary_read,canary_write))
            preserved_read = os.dup(canary_read)
            owned.add(preserved_read)
            os.dup2(canary_write, read)
            owned.add(read)
            if uncertain:
                with self.assertRaises(OSError) as caught: end.close()
                self.assertIs(caught.exception, first)
            else:
                end.close()
            os.write(read,b'canary')
            self.assertEqual(os.read(preserved_read,6),b'canary')
        finally:
            if end.fd >= 0:
                end.close()
            for fd in owned: os.close(fd)


if __name__ == '__main__':
    unittest.main()
