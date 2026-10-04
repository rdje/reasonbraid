from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import threading

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import probe_harness_provider_fixture as fixture
import probe_harness_provider_lifecycle as probe
from test_harness_provider_tls_probe import report as tls_report


def report():
    process=tls_report()['material']
    value={'scope':'actual-fixed-protected-TLS-lifecycle','cases':{},'pre_child':{},
        'material':{key:process.copy() for key in ('main','alternate','wrong-name')},'runtime_query':process.copy(),
        'public_children':10,'fixture_http_posts':3,'provider_calls':0,'vm_starts':0,
        'production_transport_qualified':False,'authorization_qualified':False,'launch_qualified':False}
    for key in ('all_children_reaped_pipes_closed','all_held_descriptors_closed','source_key_bytes_unchanged',
                'source_request_bytes_unchanged','source_certificate_bytes_unchanged','original_and_replacement_objects_retained'):value[key]=True
    for case in probe.CASES:
        positive=case=='positive';hold=case in ('cancelled','deadline');http=positive or hold
        worker=process.copy();out=2068 if positive else 0 if hold else 27;diagnostic=0 if http else 100
        worker.update(output_observed_bytes=out+diagnostic,output_retained_bytes=out+diagnostic)
        if hold:worker.update(outcome=case,child_exit=-15,output_complete=False,final_cpu_observed=False)
        elif not positive:worker.update(outcome='child_failed',child_exit=35 if case=='tls12-only' else 60)
        value['cases'][case]={'refused':not positive,'accepted_data':positive,'response_matches':positive,
            'threads_consumed':True,'controller_consumed':True,'no_key_in_private_diagnostic':True,
            'credential_http_children':1,'handler_errors':0,'stdout_bytes':out,'diagnostic_bytes':diagnostic,
            'response_hold_timed_out':False,'response_hold_observed':hold,'response_hold_released':hold,
            'pre_http_disconnects':0,'post_http_disconnects':int(hold),'arrival_seen':case=='cancelled',
            'cancel_after_arrival':case=='cancelled','process':worker,'requests':[{'method':'POST','tls':'TLSv1.3',
            'credential_in_body':False,'path_matches':True,'host_matches':True,'body_matches':True,
            'content_type_matches':True,'authorization_matches':True}] if http else []}
    for case in probe.PRE_CASES:
        replaced=case.endswith('-replaced');value['pre_child'][case]={'refused':True,'child_starts':0,'actual_engine_results':0,
            'same_byte_replacement':replaced,'held_named_identity_changed':replaced}
    return value


class ProviderLifecycleControls(unittest.TestCase):
    def test_complete_trust_lifecycle_identity_matrix_has_no_live_authority(self):
        self.assertTrue(probe.qualifies(report()))
        for key in ('production_transport_qualified','authorization_qualified','launch_qualified'):
            value=report();value[key]=True;self.assertFalse(probe.qualifies(value))

    def test_unknown_TLS_mode_nonprivate_material_or_bad_event_pair_refuses_before_server(self):
        with patch.object(fixture.ssl,'SSLContext') as tls,patch.object(fixture,'ThreadingHTTPServer') as server:
            for kwargs in ({'tls_version':'unknown'},{'tls_version':True},{'arrival':threading.Event()},
                           {'arrival':object(),'release':object()},{'tls_directory':object()}):
                with self.assertRaises(store.Refused):
                    with fixture.server(object(),object(),'synthetic-control',**kwargs):pass
            event=threading.Event();event.set()
            with self.assertRaises(store.Refused):
                with fixture.server(object(),object(),'synthetic-control',arrival=event,release=threading.Event()):pass
            tls.assert_not_called();server.assert_not_called()

    def test_trust_name_and_lower_version_must_refuse_before_HTTP(self):
        for case in ('untrusted-ca','wrong-name','tls12-only'):
            for field,bad in (('accepted_data',True),('refused',False),('credential_http_children',2)):
                value=report();value['cases'][case][field]=bad;self.assertFalse(probe.qualifies(value))
            value=report();value['cases'][case]['requests']=[{'method':'POST'}];self.assertFalse(probe.qualifies(value))
            value=report();value['cases'][case]['process']['child_exit']=4;self.assertFalse(probe.qualifies(value))

    def test_cancel_requires_actual_arrival_then_cancel_and_held_response(self):
        for key,bad in (('arrival_seen',False),('cancel_after_arrival',False),('response_hold_observed',False),
                        ('response_hold_released',False),('response_hold_timed_out',True),('controller_consumed',False),('stdout_bytes',1)):
            value=report();value['cases']['cancelled'][key]=bad;self.assertFalse(probe.qualifies(value))
        value=report();value['cases']['cancelled']['process']['outcome']='completed';self.assertFalse(probe.qualifies(value))

    def test_deadline_partial_resource_claims_and_uncertain_cleanup_refuse(self):
        for field,bad in (('outcome','completed'),('child_exit',False),('output_complete',True),('direct_child_reaped',False),
                          ('group_signals_confirmed',False),('hard_caps',True),('peak_memory_bytes',1),('sample_count',0),
                          ('cpu_observed_seconds',float('nan')),('footprint_guard_bytes',1),('accounting_scope','guest')):
            value=report();value['cases']['deadline']['process'][field]=bad;self.assertFalse(probe.qualifies(value))
        value=report();value['cases']['deadline']['stdout_bytes']=False;self.assertFalse(probe.qualifies(value))

    def test_prechild_requires_zero_starts_and_actual_same_byte_identity_change(self):
        for case in probe.PRE_CASES:
            for field,bad in (('refused',False),('child_starts',1),('child_starts',False),('actual_engine_results',1)):
                value=report();value['pre_child'][case][field]=bad;self.assertFalse(probe.qualifies(value))
            if case.endswith('-replaced'):
                for field in ('same_byte_replacement','held_named_identity_changed'):
                    value=report();value['pre_child'][case][field]=False;self.assertFalse(probe.qualifies(value))

    def test_missing_cases_threads_sources_or_forged_counters_never_qualify(self):
        value=report();del value['cases']['deadline'];self.assertFalse(probe.qualifies(value))
        value=report();del value['pre_child']['profile-replaced'];self.assertFalse(probe.qualifies(value))
        for key in ('public_children','fixture_http_posts','provider_calls','vm_starts'):
            value=report();value[key]=True;self.assertFalse(probe.qualifies(value))
        for key in ('all_children_reaped_pipes_closed','all_held_descriptors_closed','source_key_bytes_unchanged',
                    'source_request_bytes_unchanged','source_certificate_bytes_unchanged','original_and_replacement_objects_retained'):
            value=report();value[key]=1;self.assertFalse(probe.qualifies(value))
