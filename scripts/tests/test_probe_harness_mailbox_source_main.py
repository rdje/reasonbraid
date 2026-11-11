"""Closed DATA/selector controls for probe_harness_mailbox_source_main.py.

These tests create no source/runtime/TLS qualification or owner from DATA.
"""
import copy
import hashlib
from pathlib import Path
import subprocess
import sys
import unittest

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
import probe_harness_mailbox_source_main as probe
from test_probe_harness_mailbox_source_transport import report_data as original_data


def report_data():
    report=original_data()
    report.pop('native_children')
    report.update(scope=probe.SCOPE,source_entrypoint=probe.ENTRY,work='target/private/main-example',
        source_native_child_count=None,source_native_rows_observed=False,runtime_qualification_renewed=False,
        source_read_error_kind=None,source_error_log=None,response_not_created=False,
        alternative_tls_material=None,fixture_responses_written=1,parent_cancel_probe=None,source_pending_probe=None)
    body=probe.full_response(probe.ANSWER)
    report['source']={**dict.fromkeys(probe.SOURCE_FLAGS,True),'response_bytes':len(body),
        'response_sha256':hashlib.sha256(body).hexdigest(),'calls':1,'input_tokens':1,'output_tokens':1}
    return report


class FixedSourceMainDiagnosticControls(unittest.TestCase):
    def test_complete_symbolic_data_keeps_unobserved_rows_unknown(self):
        data=report_data()
        self.assertTrue(probe.qualifies(data))
        self.assertIsNone(data['source_native_child_count'])
        self.assertFalse(data['source_native_rows_observed'])
        self.assertFalse(data['runtime_qualification_renewed'])
        for value in (None,[],{},True,'main'):
            self.assertFalse(probe.qualifies(value))
        data['diagnostic_qualified']=True
        self.assertTrue(probe.qualifies(data))  # Field is a grade, never evidence.

    def test_closed_observations_types_labels_and_authority_limits(self):
        data=report_data()
        mutations=[(name,False) for name in probe.PARENT_FLAGS]
        mutations += [('source_entrypoint','scripts/other.py'),('scope','other'),('case','other'),
            ('host_profile','darwin-27.999-arm64'),('source_exit',True),('source_exit',1),
            ('parent_native_children',True),('parent_native_children',1),('source_native_child_count',2),
            ('source_native_rows_observed',True),('runtime_qualification_renewed',True),
            ('input_bytes',True),('input_sha256','b'*64),('request_bytes',0),('request_sha256','b'*64),
            ('original_node_qualified',True),('production_transport_qualified',True),('launch_qualified',True),
            ('vm_starts',1),('live_provider_calls',1),('native_children',4),('accounting_authority',True)]
        for key,value in mutations:
            with self.subTest(parent=key,value=value):
                changed=copy.deepcopy(data);changed[key]=value;self.assertFalse(probe.qualifies(changed))
        for key in data:
            changed=copy.deepcopy(data);del changed[key];self.assertFalse(probe.qualifies(changed),key)
        mutations=[(name,False) for name in probe.SOURCE_FLAGS]
        mutations += [('response_bytes',True),('response_bytes',1),('response_sha256','b'*64),
            ('calls',True),('calls',0),('input_tokens',None),('output_tokens',False),('native_children',2),
            ('runtime_query',{}),('process',{})]
        for key,value in mutations:
            changed=copy.deepcopy(data);changed['source'][key]=value;self.assertFalse(probe.qualifies(changed),key)
        for key,value in [('tls','TLSv1.2'),('authorization_matches',False),('body_matches',False),
                          ('credential_in_body',True),('body_sha256','b'*64)]:
            changed=copy.deepcopy(data);changed['http_requests'][0][key]=value;self.assertFalse(probe.qualifies(changed))
        changed=copy.deepcopy(data);changed['http_requests']*=2;self.assertFalse(probe.qualifies(changed))
        changed=copy.deepcopy(data);changed['material']['group_signals_confirmed']=False;self.assertFalse(probe.qualifies(changed))

    def test_fixed_selector_refuses_before_material_or_source_work(self):
        result=subprocess.run([sys.executable,'-B','scripts/project_env.py',sys.executable,'-B',
            'scripts/probe_harness_mailbox_source_main.py','--private-selector'],cwd=ROOT,
            capture_output=True,text=True,timeout=5)
        self.assertNotEqual(result.returncode,0)
        self.assertEqual(result.stdout,'')
        self.assertEqual(result.stderr.strip(),'fixed source-main diagnostic accepts no selectors')


if __name__=='__main__':unittest.main()
