import json
import os
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_provider_response as response
import harness_provider_credentials as credentials
import harness_private_store as store
from test_harness_provider_credentials import key_fixture,frame,KEY
from probe_harness_startup import response_stream


def output(body=None,metadata=b'200\n0\n0\ntext/event-stream\n'):
    return (response_stream() if body is None else body)+response.MARKER+metadata


def process(raw):
    return {'outcome':'completed','child_exit':0,'direct_child_reaped':True,'group_signals_confirmed':True,
            'output_complete':True,'final_cpu_observed':True,'strength':'monitored','accounting_scope':'trusted-direct-process',
            'hard_caps':False,'launch_qualified':False,'peak_memory_bytes':None,'process_tree_cpu_seconds':None,
            'process_tree_memory_bytes':None,'output_retained_bytes':len(raw),'output_observed_bytes':len(raw)}


def lease(profile,cancel=None):
    return credentials.CredentialLease(profile,credentials.ValidatedRequest(profile,frame(profile)),
                                       deadline=time.monotonic()+5,cancel=cancel)


def admit(key,raw,**kwargs):return response.AcceptedStream(key,raw,kwargs.get('stderr',b''),kwargs.get('process',process(raw)))


def event(value):return b'data: '+json.dumps(value).encode()+b'\n\n'


class ProviderResponseControls(unittest.TestCase):
    def test_valid_request_replacement_refuses_before_or_after_stream_admission(self):
        with key_fixture() as (_,profile,_),lease(profile) as key:
            original = key.request
            accepted = admit(key,output())
            for text in ('distinct later request', 'synthetic request'):
                replacement = credentials.ValidatedRequest(profile,frame(profile,text))
                self.assertIsNot(replacement,original)
                key.request = replacement
                with self.assertRaises(store.Refused): key.check()
                with self.assertRaises(store.Refused): admit(key,output())
                with self.assertRaises(store.Refused): accepted.check_origin(key)
            key.request = original
            key.check(); accepted.check_origin(key)

    def test_six_actual_CLI_shaped_events_stay_exact_and_receipt_is_private(self):
        with key_fixture() as (_,profile,_),lease(profile) as key:
            accepted=admit(key,output())
            self.assertEqual(accepted.body,response_stream());self.assertEqual(len(accepted.events),6)
            exposed=accepted.events;exposed[0]['type']='changed'
            self.assertEqual(accepted.events[0]['type'],'response.created')
            self.assertEqual(accepted.body,response_stream())
            self.assertNotIn(KEY,repr(accepted)+json.dumps(accepted.receipt()))
            self.assertNotIn('resp_probe',json.dumps(accepted.receipt()))
            self.assertFalse(accepted.receipt()['usage_qualified']);self.assertFalse(accepted.receipt()['transport_qualified'])
            with self.assertRaises(AttributeError):accepted.body=b'changed'

    def test_data_only_comments_matching_labels_and_CRLF_preserve_original_bytes(self):
        with key_fixture() as (_,profile,_),lease(profile) as key:
            for body in (event({'type':'response.completed'}),b': bounded comment\n\n'+event({'type':'response.completed'}),
                         b'event: response.completed\n'+event({'type':'response.completed'}),response_stream().replace(b'\n',b'\r\n')):
                self.assertEqual(admit(key,output(body)).body,body)
            raw=output(metadata=b'200\n0\n0\nText/Event-Stream; charset="utf-8"\n')
            self.assertEqual(admit(key,raw).body,response_stream())

    def test_raw_and_JSON_escaped_key_in_values_keys_or_metadata_refuses_coarsely(self):
        escaped=''.join('\\u%04x'%ord(c) for c in KEY)
        bodies=[event({'type':'response.completed','text':KEY}),
                ('data: {"type":"response.completed","text":"'+escaped+'"}\n\n').encode(),
                ('data: {"type":"response.completed","'+escaped+'":"hidden"}\n\n').encode()]
        with key_fixture() as (_,profile,_),lease(profile) as key:
            for raw in [output(b) for b in bodies]+[output(metadata=('200\n0\n0\n'+KEY+'\n').encode())]:
                with self.assertRaises(store.Refused) as error:admit(key,raw)
                self.assertEqual(str(error.exception),'protected provider response refused')
                self.assertNotIn(KEY,str(error.exception))

    def test_terminal_status_trust_redirect_content_type_and_partial_metadata_refuse(self):
        with key_fixture() as (_,profile,_),lease(profile) as key:
            for metadata in (b'302\n0\n0\ntext/event-stream\n',b'200\n1\n0\ntext/event-stream\n',
                             b'200\n0\n1\ntext/event-stream\n',b'200\n0\n0\napplication/json\n',
                             b'200\n0\n0\ntext/event-stream',b'200\n0\n0\ntext/event-stream\nextra\n',b'x'*1025):
                with self.assertRaises(store.Refused):admit(key,output(metadata=metadata))
            with self.assertRaises(store.Refused):admit(key,response_stream())

    def test_unknown_partial_unreaped_nonzero_or_forged_bool_child_evidence_refuses(self):
        with key_fixture() as (_,profile,_),lease(profile) as key:
            raw=output()
            for field,bad in (('outcome','cleanup_unknown'),('child_exit',1),('child_exit',False),
                              ('direct_child_reaped',False),('group_signals_confirmed',False),('output_complete',False),
                              ('final_cpu_observed',False),('hard_caps',True),('peak_memory_bytes',1),
                              ('output_retained_bytes',len(raw)-1),('output_observed_bytes',len(raw)+1)):
                evidence=process(raw);evidence[field]=bad
                with self.assertRaises(store.Refused):admit(key,raw,process=evidence)
            with self.assertRaises(store.Refused):admit(key,raw,stderr=b'private diagnostic')

    def test_malformed_duplicate_nonfinite_deep_nonUTF8_or_surrogate_JSON_refuses(self):
        bad=[b'data: {"type":"response.completed","type":"response.created"}\n\n',
             b'data: {"type":"response.completed","number":NaN}\n\n',b'data: not JSON\n\n',
             b'data: {"type":"response.completed","text":"\\ud800"}\n\n',b'data: \xff\n\n']
        value={'type':'response.completed'};nested={}
        for _ in range(34):nested={'nested':nested}
        bad.append(event({**value,'deep':nested}))
        with key_fixture() as (_,profile,_),lease(profile) as key:
            for body in bad:
                with self.assertRaises(store.Refused):admit(key,output(body))

    def test_partial_multiline_mismatched_label_unknown_field_or_wrong_event_type_refuses(self):
        bad=[b'data: {"type":"response.completed"}\n',b'data: {"type":"response.completed"}\r\n\r',
             b'event: response.created\n'+event({'type':'response.completed'}),
             b'event: response.completed\n\n',event({'type':'unknown'}),event({'type':'response.completed','sequence_number':True}),
             b'id: remote-reference\n'+event({'type':'response.completed'}),
             b'data: {}\ndata: {}\n\n',b': comment only\n\n',b'data: [DONE]\n\n']
        with key_fixture() as (_,profile,_),lease(profile) as key:
            for body in bad:
                with self.assertRaises(store.Refused):admit(key,output(body))

    def test_response_event_count_text_and_diagnostic_bounds_refuse(self):
        with key_fixture() as (_,profile,_),lease(profile) as key:
            for body in (b'x'*(response.MAX_RESPONSE_BYTES+1),event({'type':'response.completed'})*257,
                         event({'type':'response.completed','text':'x'*65537})):
                with self.assertRaises(store.Refused):admit(key,output(body))
            with self.assertRaises(store.Refused):admit(key,output(),stderr=b'x'*8193)

    def test_closed_replaced_cancelled_expired_or_changed_during_parse_key_refuses(self):
        with key_fixture() as (_,profile,_),lease(profile) as key:
            key.close()
            with self.assertRaises(store.Refused):admit(key,output())
        with key_fixture() as (_,profile,_),lease(profile) as key:
            os.rename('api-key.json','old-key',src_dir_fd=profile.credential_directory.fd,dst_dir_fd=profile.credential_directory.fd)
            with self.assertRaises(store.Refused):admit(key,output())
        with key_fixture() as (_,profile,_):
            cancel=threading.Event()
            with lease(profile,cancel) as key:
                original=response.events
                def parsing(body,secret):
                    result=original(body,secret);cancel.set();return result
                with patch.object(response,'events',side_effect=parsing):
                    with self.assertRaises(store.Refused):admit(key,output())
        with key_fixture() as (_,profile,_),lease(profile) as key:
            with patch.object(credentials.time,'monotonic',return_value=key.deadline+1):
                with self.assertRaises(store.Refused):admit(key,output())
            with self.assertRaises(store.Refused):admit(object(),output())
