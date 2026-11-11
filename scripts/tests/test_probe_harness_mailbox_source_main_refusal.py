"""Closed DATA/selector controls for probe_harness_mailbox_source_main_refusal.py.

Also checks probe_harness_mailbox_source_main.py refusal grading; no native proof.
"""
import copy
from pathlib import Path
import subprocess
import sys
import unittest

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
import probe_harness_mailbox_source_main as main
import probe_harness_mailbox_source_main_refusal as refusal
from test_probe_harness_mailbox_source_main import report_data
from test_probe_harness_mailbox_source_main_protocol import protocol_data


def refusal_data(case):
    value=protocol_data('foreign-call');value['case']=case
    if case=='wrong-trust':
        value['parent_native_children']=3;value['alternative_tls_material']=copy.deepcopy(value['material'])
    if case in ('raw-key','escaped-value','escaped-key'):
        value['http_requests']=report_data()['http_requests'];value['fixture_responses_written']=1
    return value


class SourceMainTLSRefusalControls(unittest.TestCase):
    def test_closed_valid_refusal_data_is_never_positive_or_protocol_proof(self):
        for case in main.TLS_CASES:
            value=refusal_data(case);self.assertTrue(main.qualifies_tls(value),case)
            self.assertFalse(main.qualifies(value));self.assertFalse(main.qualifies_protocol(value))
            for key in value:
                changed=copy.deepcopy(value);del changed[key];self.assertFalse(main.qualifies_tls(changed),key)
        for value in (None,[],{},True,'case'):self.assertFalse(main.qualifies_tls(value))

    def test_real_boundary_unknown_rows_and_scope_facts_are_required(self):
        for case in main.TLS_CASES:
            original=refusal_data(case)
            changes=[(name,False) for name in main.PARENT_FLAGS if name!='response_readback_matches']
            changes += [('source_exit',True),('source_exit',0),('response_not_created',False),
                ('source_read_error_kind',None),('source_error_log',None),('source_native_child_count',2),
                ('source_native_rows_observed',True),('parent_native_children',True),
                ('original_node_qualified',True),('runtime_qualification_renewed',True),
                ('live_provider_calls',1),('vm_starts',1),('fixture_responses_written',True),
                ('native_children',4),('request_sha256','b'*64)]
            for key,value in changes:
                with self.subTest(case=case,parent=key):
                    changed=copy.deepcopy(original);changed[key]=value;self.assertFalse(main.qualifies_tls(changed))
            for key,value in [('ready_matched',False),('dispatch_sent',False),('response_received',True),
                ('completion_received',True),('calls',0),('input_tokens',0),('native_children',2),('process',{})]:
                changed=copy.deepcopy(original);changed['source'][key]=value;self.assertFalse(main.qualifies_tls(changed),key)
            changed=copy.deepcopy(original)
            if case=='wrong-trust':changed['alternative_tls_material']['group_signals_confirmed']=False
            else:changed['alternative_tls_material']=copy.deepcopy(original['material'])
            self.assertFalse(main.qualifies_tls(changed))
            changed=copy.deepcopy(original)
            if changed['http_requests']:changed['http_requests'][0]['tls']='TLSv1.2'
            else:changed['http_requests']=report_data()['http_requests']
            self.assertFalse(main.qualifies_tls(changed))

    def test_fixed_cli_refuses_selectors_before_source_or_material(self):
        result=subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,'-B',
            'scripts/probe_harness_mailbox_source_main_refusal.py','--private-selector'],cwd=ROOT,
            capture_output=True,text=True,timeout=5)
        self.assertNotEqual(result.returncode,0);self.assertEqual(result.stdout,'')
        self.assertEqual(result.stderr.strip(),'fixed source-main TLS refusal diagnostic accepts no selectors')


if __name__=='__main__':unittest.main()
