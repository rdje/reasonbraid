"""DATA/selector controls for probe_harness_mailbox_source_main_protocol.py.

Also covers probe_harness_mailbox_source_main.py closed protocol refusal grading.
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
import probe_harness_mailbox_source_main_protocol as protocol
import harness_private_store as store
from test_probe_harness_mailbox_source_main import report_data


def protocol_data(case):
    value=report_data();value['case']=case
    value.update(response_not_created=True,response_readback_matches=False,source_exit=0 if case=='parent-eof' else 1,
        http_requests=[],source_read_error_kind=None if case=='parent-eof' else '_SourceEnded',
        source_error_log=None if case=='parent-eof' else value['work']+'/attempts/call-1/source-error.log',
        fixture_responses_written=0)
    value['source']={**dict.fromkeys(main.SOURCE_FLAGS,False),'ready_matched':True,'dispatch_sent':case!='parent-eof',
        **dict.fromkeys(('response_bytes','response_sha256','calls','input_tokens','output_tokens'),None)}
    return value


class SourceMainProtocolControls(unittest.TestCase):
    def test_closed_protocol_data_is_not_positive_or_permission(self):
        for case in main.PROTOCOL_CASES:
            with self.subTest(case=case):
                value=protocol_data(case);self.assertTrue(main.qualifies_protocol(value));self.assertFalse(main.qualifies(value))
                for key in value:
                    changed=copy.deepcopy(value);del changed[key];self.assertFalse(main.qualifies_protocol(changed),key)
        for value in (None,[],{},True,'case'):self.assertFalse(main.qualifies_protocol(value))
        for value in ('arbitrary',True,None):
            with self.assertRaises(store.Refused):main._run_case(value)

    def test_each_refusal_owner_and_no_output_fact_is_required(self):
        for case in main.PROTOCOL_CASES:
            original=protocol_data(case)
            mutations=[(name,False) for name in main.PARENT_FLAGS if name!='response_readback_matches']
            mutations += [('source_exit',True),('source_exit',2),('response_readback_matches',True),
                ('response_not_created',False),('source_error_log','foreign'),('source_read_error_kind','other'),
                ('source_native_child_count',0),('source_native_rows_observed',True),('original_node_qualified',True),
                ('runtime_qualification_renewed',True),('production_transport_qualified',True),('launch_qualified',True),
                ('live_provider_calls',1),('vm_starts',1),('parent_native_children',True),('native_children',2),
                ('request_sha256','b'*64),('input_bytes',False),('host_profile','darwin-27.999-arm64'),
                ('http_requests',[{}])]
            for key,value in mutations:
                with self.subTest(case=case,parent=key):
                    changed=copy.deepcopy(original);changed[key]=value;self.assertFalse(main.qualifies_protocol(changed))
            for key,value in [('ready_matched',False),('dispatch_sent',case=='parent-eof'),
                ('response_received',True),('completion_received',True),('complete_call_matched',True),
                ('response_bytes',0),('calls',0),('input_tokens',0),('native_children',0)]:
                changed=copy.deepcopy(original);changed['source'][key]=value;self.assertFalse(main.qualifies_protocol(changed),key)

    def test_fixed_protocol_cli_refuses_selectors(self):
        value=subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,'-B',
            'scripts/probe_harness_mailbox_source_main_protocol.py','--private-selector'],cwd=ROOT,
            capture_output=True,text=True,timeout=5)
        self.assertNotEqual(value.returncode,0);self.assertEqual(value.stdout,'')
        self.assertEqual(value.stderr.strip(),'fixed source-main protocol diagnostic accepts no selectors')


if __name__=='__main__':unittest.main()
