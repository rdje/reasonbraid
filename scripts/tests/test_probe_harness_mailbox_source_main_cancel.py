"""DATA/selector controls for probe_harness_mailbox_source_main_cancel.py.

Also validates probe_harness_mailbox_source_main.py held-POST grades; no native proof.
"""
import copy
from pathlib import Path
import subprocess
import sys
import unittest

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'));sys.path.insert(0,str(ROOT/'scripts/tests'))
import probe_harness_mailbox_source_main as main
import probe_harness_mailbox_source_main_cancel as cancel
from test_probe_harness_mailbox_source_main import report_data
from test_probe_harness_mailbox_source_main_protocol import protocol_data


def cancel_data(case):
    value=protocol_data('foreign-call');fault=case=='parent-read-failure'
    value.update(case=case,http_requests=report_data()['http_requests'],
        source_read_error_kind='_ControlledParentReadFailure' if fault else '_SourceEnded',
        parent_cancel_probe={'post_arrived':True,'control_closed':True,'hold_observed':True,
            'hold_released':True,'hold_timed_out':False,'first_failure_preserved':fault,
            'first_read_failure':'_ControlledParentReadFailure' if fault else None})
    return value


class SourceMainCancellationControls(unittest.TestCase):
    def test_exact_closed_held_post_data_does_not_qualify_as_success(self):
        for case in main.CANCEL_CASES:
            value=cancel_data(case);self.assertTrue(main.qualifies_cancel(value))
            self.assertFalse(main.qualifies(value));self.assertFalse(main.qualifies_protocol(value));self.assertFalse(main.qualifies_tls(value))
            for key in value:
                changed=copy.deepcopy(value);del changed[key];self.assertFalse(main.qualifies_cancel(changed),key)
            changed=copy.deepcopy(value);changed['fixture_responses_written']=1
            self.assertTrue(main.qualifies_cancel(changed))  # A later server write is not source acceptance.
        for value in (None,[],{},True,'case'):self.assertFalse(main.qualifies_cancel(value))

    def test_first_failure_hold_original_control_and_actual_scope_facts_required(self):
        for case in main.CANCEL_CASES:
            value=cancel_data(case)
            for key in value['parent_cancel_probe']:
                changed=copy.deepcopy(value);del changed['parent_cancel_probe'][key];self.assertFalse(main.qualifies_cancel(changed))
            changes=[(key,False) for key in ('post_arrived','control_closed','hold_observed','hold_released')]
            changes += [('hold_timed_out',True),('first_failure_preserved',case!='parent-read-failure'),
                ('first_read_failure','other'),('new_source',True)]
            for key,field in changes:
                changed=copy.deepcopy(value);changed['parent_cancel_probe'][key]=field;self.assertFalse(main.qualifies_cancel(changed),key)
            changes=[(key,False) for key in main.PARENT_FLAGS if key!='response_readback_matches']
            changes += [('source_exit',0),('source_exit',True),('source_read_error_kind','other'),
                ('source_error_log',None),('source_native_child_count',2),('source_native_rows_observed',True),
                ('response_not_created',False),('parent_native_children',True),('fixture_responses_written',True),
                ('http_requests',[]),('live_provider_calls',1),('vm_starts',1),('original_node_qualified',True)]
            for key,field in changes:
                changed=copy.deepcopy(value);changed[key]=field;self.assertFalse(main.qualifies_cancel(changed),key)
            for key,field in [('response_received',True),('completion_received',True),('calls',0),('process',{})]:
                changed=copy.deepcopy(value);changed['source'][key]=field;self.assertFalse(main.qualifies_cancel(changed),key)

    def test_fixed_cancel_cli_refuses_selectors(self):
        result=subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,'-B',
            'scripts/probe_harness_mailbox_source_main_cancel.py','--private-selector'],cwd=ROOT,
            capture_output=True,text=True,timeout=5)
        self.assertNotEqual(result.returncode,0);self.assertEqual(result.stdout,'')
        self.assertEqual(result.stderr.strip(),'fixed source-main cancellation diagnostic accepts no selectors')


if __name__=='__main__':unittest.main()
