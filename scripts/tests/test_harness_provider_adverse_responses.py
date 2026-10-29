import copy
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import harness_provider_fixture as transport
import probe_harness_provider_adverse_responses as adverse
import probe_harness_provider_fixture as fixture
from harness_provider_response import MARKER
from probe_harness_startup import response_stream
from test_harness_provider_tls_probe import report as tls_report
from test_harness_provider_credentials import KEY


def report():
    process=tls_report()['material']
    value={'scope':'actual-fixed-protected-TLS-adverse-responses','material':process.copy(),'runtime_query':process.copy(),
        'cases':{},'public_children':12,'fixture_http_posts':10,'provider_calls':0,'vm_starts':0,
        'production_transport_qualified':False,'authorization_qualified':False,'launch_qualified':False}
    for key in ('all_children_reaped_pipes_closed','all_held_descriptors_closed','source_key_bytes_unchanged',
        'source_request_bytes_unchanged','source_certificate_bytes_unchanged','no_header_or_raw_response_file',
        'input_before_key_creation','reflection_check_before_request_persistence'): value[key]=True
    for case in fixture.RESPONSE_CASES:
        status,content_type,body=fixture.response_case(case,KEY)
        size=len(body)+len(MARKER+str(status).encode()+b'\n0\n0\n'+content_type.encode()+b'\n')
        child={**process,'output_observed_bytes':size,'output_retained_bytes':size}
        if case=='oversize': child.update(outcome='output_limit',output_complete=False,final_cpu_observed=False,
            output_observed_bytes=transport.OUTPUT_BYTES+1,output_retained_bytes=transport.OUTPUT_BYTES,child_exit=-15)
        value['cases'][case]={'refused':case!='positive','accepted_data':case=='positive','response_matches':case=='positive',
            'private_child_bytes_match_fixed_case':True,'planned_body_bytes':len(body),'threads_consumed':True,'credential_http_children':1,
            'diagnostic_bytes':0,'handler_errors':0,'pre_http_disconnects':0,'process':child,'requests':[{
                'method':'POST','tls':'TLSv1.3','credential_in_body':False,'path_matches':True,'host_matches':True,
                'body_matches':True,'content_type_matches':True,'authorization_matches':True}]}
    return value


class AdverseResponseControls(unittest.TestCase):
    def test_positive_and_nine_fixed_refusals_qualify_no_production_authority(self):
        self.assertTrue(adverse.qualifies(report()))
        for key in ('production_transport_qualified','authorization_qualified','launch_qualified'):
            value=report();value[key]=True;self.assertFalse(adverse.qualifies(value))
        for key in ('public_children','fixture_http_posts','provider_calls','vm_starts'):
            value=report();value[key]=True;self.assertFalse(adverse.qualifies(value))

    def test_actual_reflected_bytes_remain_detectable_after_json_decoding(self):
        _,_,raw=fixture.response_case('raw-key',KEY);self.assertIn(KEY.encode(),raw)
        for case in ('escaped-value','escaped-key'):
            _,_,raw=fixture.response_case(case,KEY);self.assertNotIn(KEY.encode(),raw)
            decoded=json.loads(raw[6:]);self.assertIn(KEY,json.dumps(decoded))
        self.assertEqual(fixture.response_case('positive',KEY)[2],response_stream())

    def test_unknown_case_refuses_before_opening_TLS_or_starting_server(self):
        with patch.object(fixture.ssl,'SSLContext') as tls,patch.object(fixture,'ThreadingHTTPServer') as server:
            for case in ('unknown',True,None,[],'positive\n'):
                with self.assertRaises(store.Refused):
                    with fixture.server(object(),object(),KEY,case): pass
            tls.assert_not_called();server.assert_not_called()

    def test_redirect_destination_is_fixed_typed_loopback_data(self):
        self.assertEqual(fixture.redirect_location('redirect', 12345),
                         'https://127.0.0.1:12345/forbidden-follow')
        self.assertEqual(fixture.redirect_location('redirect', None),
                         'https://forbidden.example.invalid/forbidden-follow')
        with patch.object(fixture.ssl, 'SSLContext') as tls, patch.object(fixture, 'ThreadingHTTPServer') as server:
            for case, port in [('redirect', True), ('redirect', 0), ('redirect', 65536),
                               ('redirect', '12345'), ('positive', 12345)]:
                with self.subTest(case=case, port=port), self.assertRaises(store.Refused):
                    with fixture.server(object(), object(), KEY, case, redirect_port=port):
                        pass
            tls.assert_not_called(); server.assert_not_called()

    def test_unknown_or_incompatible_action_mode_refuses_before_TLS(self):
        with patch.object(fixture.ssl, 'SSLContext') as tls, patch.object(fixture, 'ThreadingHTTPServer') as server:
            for mode, case in [(True, 'positive'), ('other', 'positive'), ([], 'positive'),
                               ('filesystem', 'redirect')]:
                with self.subTest(mode=mode, case=case), self.assertRaises(store.Refused):
                    with fixture.server(object(), object(), KEY, case, action_mode=mode):
                        pass
            tls.assert_not_called(); server.assert_not_called()

    def test_missing_case_retry_follow_or_accepted_adverse_bytes_refuse(self):
        value=report();del value['cases']['raw-key'];self.assertFalse(adverse.qualifies(value))
        value=report();value['cases']['unknown']=copy.deepcopy(value['cases']['positive']);self.assertFalse(adverse.qualifies(value))
        for case in fixture.RESPONSE_CASES[1:]:
            for key,bad in (('refused',False),('refused',1),('accepted_data',True),('private_child_bytes_match_fixed_case',False),('credential_http_children',2)):
                value=report();value['cases'][case][key]=bad;self.assertFalse(adverse.qualifies(value))
        value=report();value['cases']['redirect']['requests'].append({'method':'GET'});self.assertFalse(adverse.qualifies(value))

    def test_incomplete_child_uncertain_cleanup_or_unknown_handler_refuses(self):
        for case in fixture.RESPONSE_CASES:
            for key in ('direct_child_reaped','group_signals_confirmed'):
                value=report();value['cases'][case]['process'][key]=False;self.assertFalse(adverse.qualifies(value))
            for key,bad in (('threads_consumed',1),('handler_errors',1),('diagnostic_bytes',1),('planned_body_bytes',True)):
                value=report();value['cases'][case][key]=bad;self.assertFalse(adverse.qualifies(value))
        value=report();value['cases']['positive']['process']['output_observed_bytes']+=1;self.assertFalse(adverse.qualifies(value))

    def test_oversize_is_partial_guard_evidence_never_complete_or_hard_resource_success(self):
        for key,bad in (('outcome','completed'),('output_complete',True),('output_retained_bytes',transport.OUTPUT_BYTES+1),
                        ('output_observed_bytes',transport.OUTPUT_BYTES),('hard_caps',True),('peak_memory_bytes',1),
                        ('sample_count',0),('cpu_observed_seconds',float('nan')),('child_exit',False),('footprint_guard_bytes',1)):
            value=report();value['cases']['oversize']['process'][key]=bad;self.assertFalse(adverse.qualifies(value))

    def test_exact_request_TLS_and_unchanged_sources_are_required(self):
        for case in fixture.RESPONSE_CASES:
            for key,bad in (('tls','TLSv1.2'),('authorization_matches',1),('body_matches',False),('credential_in_body',True)):
                value=report();value['cases'][case]['requests'][0][key]=bad;self.assertFalse(adverse.qualifies(value))
        for key in ('all_children_reaped_pipes_closed','all_held_descriptors_closed','source_key_bytes_unchanged','source_request_bytes_unchanged',
                    'source_certificate_bytes_unchanged','no_header_or_raw_response_file'):
            value=report();value[key]=False;self.assertFalse(adverse.qualifies(value))
