import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import probe_harness_provider_tls as probe
import harness_private_store as store


def report():
    process={'outcome':'completed','child_exit':0,'direct_child_reaped':True,'group_signals_confirmed':True,
             'output_complete':True,'final_cpu_observed':True,'strength':'monitored',
             'accounting_scope':'trusted-direct-process','hard_caps':False,'peak_memory_bytes':None,
             'process_tree_cpu_seconds':None,'process_tree_memory_bytes':None,'launch_qualified':False,
             'sample_count':1,'process_start_token':123,'cpu_guard_seconds':2,'footprint_guard_bytes':128*1024*1024,
             'interval_seconds':0.02,'cpu_observed_seconds':0.01,'footprint_max_observed_bytes':81992,
             'elapsed_seconds':0.1,'output_observed_bytes':100,'output_retained_bytes':100}
    value={'tls_backend':probe.TLS_BACKEND,'tls_library':probe.TLS_LIBRARY,'backend_query':{**process},
           'selected_backend_observed':True,'os_curl_version_observed':True,
           'os_curl_minimum_refusal':{'process':{**process,'outcome':'child_failed','child_exit':4},
                                     'threads_consumed':True,'handler_errors':0,'pre_http_disconnects':0,'requests':[],'metadata':{'status':0}},
           'scope':'native-public-curl-tls-contract','curl_version':probe.CURL_VERSION,'material':process,
           'provider_calls':0,'vm_starts':0,'credential_reads':0,'system_trust_positive_qualified':False,
           'production_transport_qualified':False,'launch_qualified':False,'cases':{}}
    for case in probe.CASES:
        positive=case in ('fixture-trust','redirect')
        worker={**process} if positive else {**process,'outcome':'child_failed','child_exit':35 if case=='tls12-only' else 60}
        value['cases'][case]={'process':worker,'threads_consumed':True,'handler_errors':0,'pre_http_disconnects':0,
            'metadata':{'status':(302 if case=='redirect' else 200) if positive else 0,
                        'verify_result':0 if positive else 1,'redirects':0,'fixed_response_matches':positive},
            'requests':[{'method':'POST','path_is_responses':True,'request_matches':True,
                         'authorization_absent':True,'host_matches':True,'tls':'TLSv1.3'}] if positive else []}
    return value


class ProviderTlsControls(unittest.TestCase):
    def test_complete_fixture_contract_qualifies_without_production_or_system_trust_positive(self):
        self.assertTrue(probe.qualifies(report()))
        for flag in ('system_trust_positive_qualified','production_transport_qualified','launch_qualified'):
            value=report();value[flag]=True;self.assertFalse(probe.qualifies(value))
        for field in ('credential_reads','provider_calls','vm_starts'):
            value=report();value[field]=1;self.assertFalse(probe.qualifies(value))
            value[field]=False;self.assertFalse(probe.qualifies(value))

    def test_backend_intent_and_version_alone_do_not_qualify_actual_negatives(self):
        for field,bad in (('tls_backend','secure-transport'),('tls_library','unknown'),
                          ('selected_backend_observed',False),('os_curl_version_observed',False)):
            value=report();value[field]=bad;self.assertFalse(probe.qualifies(value))
        value=report();value['backend_query']['outcome']='child_failed';self.assertFalse(probe.qualifies(value))
        value=report();value['os_curl_minimum_refusal']['process']['child_exit']=60;self.assertFalse(probe.qualifies(value))
        for case in ('system-trust','wrong-host','tls12-only'):
            value=report();value['cases'][case]['process']['child_exit']=4;self.assertFalse(probe.qualifies(value))

    def test_missing_duplicate_or_unconsumed_case_never_qualifies(self):
        value=report();del value['cases']['system-trust'];self.assertFalse(probe.qualifies(value))
        value=report();value['cases']['extra']=copy.deepcopy(value['cases']['fixture-trust']);self.assertFalse(probe.qualifies(value))
        for case in probe.CASES:
            value=report();value['cases'][case]['threads_consumed']=False;self.assertFalse(probe.qualifies(value))

    def test_unknown_cleanup_incomplete_output_or_wrong_child_outcome_refuses(self):
        for field,bad in (('direct_child_reaped',False),('group_signals_confirmed',False),('output_complete',False),
                          ('final_cpu_observed',False),('hard_caps',True),('peak_memory_bytes',123),
                          ('sample_count',0),('cpu_guard_seconds',3),('footprint_guard_bytes',256*1024*1024),
                          ('cpu_observed_seconds',float('nan')),('footprint_max_observed_bytes',-1),
                          ('process_start_token',0),('interval_seconds',0.1),('output_observed_bytes',99),
                          ('elapsed_seconds',float('inf')),('output_retained_bytes',8193),('child_exit',True),('outcome','observation_unknown')):
            value=report();value['cases']['fixture-trust']['process'][field]=bad;self.assertFalse(probe.qualifies(value))
        value=report();value['material']['outcome']='child_failed';self.assertFalse(probe.qualifies(value))

    def test_tls_lower_version_wrong_host_authorization_or_changed_body_never_qualifies(self):
        for field,bad in (('tls','TLSv1.2'),('host_matches',False),('authorization_absent',False),
                          ('request_matches',False),('path_is_responses',False),('method','GET')):
            value=report();value['cases']['fixture-trust']['requests'][0][field]=bad;self.assertFalse(probe.qualifies(value))

    def test_failed_trust_and_protocol_cases_require_zero_http_requests(self):
        for case in ('system-trust','wrong-host','tls12-only'):
            value=report();value['cases'][case]['requests']=[{'method':'POST'}];self.assertFalse(probe.qualifies(value))
            value=report();value['cases'][case]['process']['child_exit']=0;self.assertFalse(probe.qualifies(value))
            value=report();value['cases'][case]['metadata']['status']=200;self.assertFalse(probe.qualifies(value))

    def test_redirect_is_observed_once_without_follow_or_success_promotion(self):
        value=report();value['cases']['redirect']['metadata']['redirects']=1;self.assertFalse(probe.qualifies(value))
        value=report();value['cases']['redirect']['requests'].append({'method':'GET'});self.assertFalse(probe.qualifies(value))
        value=report();value['cases']['redirect']['metadata']['status']=200;self.assertFalse(probe.qualifies(value))

    def test_fixed_arguments_use_supported_separate_values_and_no_follow_or_proxy(self):
        class Curl: path=Path('/usr/bin/curl')
        for case in probe.CASES:
            args=probe.arguments(Curl(),12345,case)
            self.assertLessEqual(len(args),32)
            self.assertTrue(all(args))
            self.assertEqual(args[args.index('--noproxy')+1],'*')
            self.assertEqual(args[args.index('--proto')+1],'=https')
            self.assertEqual(args[args.index('--tls-max')+1],'1.3')
            self.assertEqual(args[args.index('--retry')+1],'0')
            self.assertIn('--tlsv1.3',args)
            self.assertNotIn('--location',args);self.assertNotIn('--insecure',args)
            self.assertNotIn('--config',args)
            self.assertEqual(args[:2],['/usr/bin/curl','-q'])
            mapping=args[args.index('--connect-to')+1]
            self.assertTrue(mapping.endswith(':443:127.0.0.1:12345'))
            self.assertEqual('--cacert' in args,case!='system-trust')
        for port in (True,0,65536):
            with self.assertRaises(store.Refused):probe.arguments(Curl(),port,'fixture-trust')
        with self.assertRaises(store.Refused):probe.arguments(Curl(),12345,'guest-selected')

    def test_expected_disconnects_are_counted_but_unknown_handler_errors_refuse(self):
        state={'pre_http_disconnects':0}
        def disconnected():raise ConnectionResetError('private diagnostic')
        probe.connection_boundary(disconnected,state)
        self.assertEqual(state['pre_http_disconnects'],1)
        def unexpected():raise ValueError('private diagnostic')
        with self.assertRaises(ValueError):probe.connection_boundary(unexpected,state)
        for case in probe.CASES:
            value=report();value['cases'][case]['handler_errors']=1;self.assertFalse(probe.qualifies(value))
        value=report();value['os_curl_minimum_refusal']['handler_errors']=1;self.assertFalse(probe.qualifies(value))

    def test_metadata_requires_exact_bounded_terminal_fields(self):
        self.assertEqual(probe.metadata(probe.RESPONSE+b'\nRB_TLS_META 200 0 0\n'),
                         {'status':200,'verify_result':0,'redirects':0,'fixed_response_matches':True})
        for raw in (b'',b'RB_TLS_META 200 0 0\n',b'\nRB_TLS_META 200 0 0\nextra',b'x'*8193,
                    b'\nRB_TLS_META 200 nan 0\n',b'\nRB_TLS_META 200 0 -1\n'):
            with self.assertRaises(store.Refused):probe.metadata(raw)
        self.assertFalse(probe.metadata(b'changed\nRB_TLS_META 200 0 0\n')['fixed_response_matches'])
