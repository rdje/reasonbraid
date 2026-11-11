"""Closed DATA/CLI controls for actual-main pending cleanup diagnostics.

Also covers probe_harness_mailbox_source_main_pending_child.py and the shared
probe_harness_mailbox_source_main.py grader; creates no native authority.
"""
import copy
from pathlib import Path
import subprocess
import sys
import unittest

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'));sys.path.insert(0,str(ROOT/'scripts/tests'))
import probe_harness_mailbox_source_main as main
import probe_harness_mailbox_source_main_pending as pending
from test_probe_harness_mailbox_source_main_protocol import protocol_data
from test_probe_harness_mailbox_source_main import report_data as positive_data
from test_probe_harness_mailbox_source_pending import report_data as old_pending_data


def report_data():
    row=protocol_data('foreign-call')
    process=old_pending_data()['source']['process']
    probe={**dict.fromkeys(main.PENDING_FLAGS,True),
        'scope':'actual-main-pending-post-cleanup-observation', 'main_status':1,
        'original_roots':1,'injected_refusals':1,'native_recoveries':1,'native_children':2,
        'inspection_errors':0,'recovered_child_exit':0,
        'original_pending_process':copy.deepcopy(process),'retained_process':copy.deepcopy(process)}
    row.update(case='cleanup-pending',source_entrypoint=main.PENDING_ENTRY,
        http_requests=positive_data()['http_requests'],fixture_responses_written=1,
        source_native_child_count=2,source_native_rows_observed=True,source_pending_probe=probe)
    return row


class MainPendingCleanupControls(unittest.TestCase):
    def test_closed_unknown_row_and_actual_later_join_remain_distinct(self):
        value=report_data();self.assertTrue(main.qualifies_pending(value))
        self.assertFalse(value['source_pending_probe']['retained_process']['direct_child_reaped'])
        self.assertTrue(value['source_pending_probe']['child_reaped_after_recovery'])
        for grade in (main.qualifies,main.qualifies_protocol,main.qualifies_tls,main.qualifies_cancel):
            self.assertFalse(grade(value))
        for name in value:
            changed=copy.deepcopy(value);del changed[name];self.assertFalse(main.qualifies_pending(changed),name)
        for name in value['source_pending_probe']:
            changed=copy.deepcopy(value);del changed['source_pending_probe'][name]
            self.assertFalse(main.qualifies_pending(changed),name)
        for invalid in (None,[],{},True,'cleanup-pending'):self.assertFalse(main.qualifies_pending(invalid))

    def test_lost_actual_custody_causes_or_upgraded_uncertain_rows_refuse(self):
        value=report_data()
        for name in main.PENDING_FLAGS:
            changed=copy.deepcopy(value);changed['source_pending_probe'][name]=False
            self.assertFalse(main.qualifies_pending(changed),name)
        changes=[('native_children',True),('inspection_errors',1),('original_roots',2),
            ('injected_refusals',2),('native_recoveries',True),('recovered_child_exit',True),
            ('main_status',0),('extra_owner',True)]
        for name,field in changes:
            changed=copy.deepcopy(value);changed['source_pending_probe'][name]=field
            self.assertFalse(main.qualifies_pending(changed),name)
        for name,field in [('outcome','completed'),('child_exit',0),('direct_child_reaped',True),
                ('group_signals_confirmed',True),('sample_count',True),('cpu_observed_seconds',float('nan'))]:
            changed=copy.deepcopy(value)
            for key in ('retained_process','original_pending_process'):
                changed['source_pending_probe'][key][name]=field
            self.assertFalse(main.qualifies_pending(changed),name)
        changed=copy.deepcopy(value);changed['source_pending_probe']['retained_process']['sample_count']=2
        self.assertFalse(main.qualifies_pending(changed))
        for name,field in [('source_entrypoint',main.ENTRY),('source_native_child_count',True),
                ('source_native_rows_observed',False),('source_exit',0),('source_error_log',None),
                ('response_not_created',False),('http_requests',[]),('original_node_qualified',True)]:
            changed=copy.deepcopy(value);changed[name]=field;self.assertFalse(main.qualifies_pending(changed),name)

    def test_fixed_parent_and_child_reject_selectors_before_native(self):
        for script,message in (
                ('probe_harness_mailbox_source_main_pending.py','fixed main pending-cleanup diagnostic accepts no selectors'),
                ('probe_harness_mailbox_source_main_pending_child.py','fixed main pending-cleanup child accepts no selectors')):
            result=subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,'-B',
                'scripts/'+script,'--private-selector'],cwd=ROOT,capture_output=True,text=True,timeout=5)
            self.assertNotEqual(result.returncode,0);self.assertEqual(result.stdout,'')
            self.assertEqual(result.stderr.strip(),message)


if __name__=='__main__':unittest.main()
