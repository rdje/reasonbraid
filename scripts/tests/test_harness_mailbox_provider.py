"""Exact full carrier DATA/file controls; no actual VM/provider qualification."""
import copy
from contextlib import contextmanager
from dataclasses import replace
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_inference_broker as broker
import harness_mailbox_provider as mailbox
from harness_mailbox_input import MailboxInput
import harness_private_store as store
from test_harness_mailbox_input import private_work,sample,encode


def full_input():
    return encode(sample())+b' '*10


def body(raw):
    return {'model':mailbox.MODEL,'stream':True,'store':False,'input':[
        {'role':'user','content':[{'type':'input_text','text':'earlier CLI environment'}]},
        {'role':'user','content':[{'type':'input_text','text':raw.decode()}]},
        {'role':'assistant','content':[{'type':'output_text','text':'later history'}]}]}


def frame(value):
    return json.dumps({'version':1,'method':'POST','path':'/v1/responses','body':value},
                      separators=(',',':')).encode()


@contextmanager
def gateway():
    raw=full_input();cancel=threading.Event();cut=time.monotonic()+5
    with private_work() as work,MailboxInput(work,raw,deadline=cut,cancel=cancel.is_set) as original:
        policy=broker.Policy('http://127.0.0.1:9/v1/responses',mailbox.MODEL,cut,
                             max_response_bytes=mailbox.MAX_RESPONSE_BYTES)
        version=subprocess.CompletedProcess([],0,stdout='curl 8.4.0 fixture\n')
        with patch.object(broker.subprocess,'run',return_value=version):
            carrier=mailbox.MailboxDiagnosticBroker(policy,'synthetic-'+'a'*32,original)
        yield carrier,original,work,cancel


class MailboxProviderControls(unittest.TestCase):
    def test_full_exact_final_text_encoded_unchanged_without_widening_default(self):
        raw=full_input();value=body(raw);prior=copy.deepcopy(value)
        self.assertEqual(len(raw),413136)
        policy=broker.Policy('http://127.0.0.1:9/v1/responses',mailbox.MODEL,time.monotonic()+3)
        request=frame(value);self.assertLess(len(request),policy.max_request_bytes)
        with self.assertRaises(broker.Refused):broker.safe_body(request,policy)
        encoded=broker._safe_body(request,policy,_validate=lambda data:mailbox.validate_mailbox_body(data,raw))
        self.assertEqual(json.loads(encoded)['input'][1]['content'][0]['text'].encode(),raw)
        self.assertEqual(value,prior) # Validation projection never mutates source.
        self.assertEqual(json.loads(encoded)['max_output_tokens'],2048)

    def test_only_exact_final_user_value_gets_mailbox_bound(self):
        raw=full_input();good=body(raw);bad=[]
        value=body(raw);value['input'][1]['content'][0]['text']+=' ';bad.append(value)
        value=body(raw);value['input'].append({'role':'user','content':[{'type':'input_text','text':'replacement'}]});bad.append(value)
        value=body(raw);value['input'].insert(0,copy.deepcopy(value['input'][1]));bad.append(value)
        value=body(raw);value['input'][1]['content'].append({'type':'input_text','text':''});bad.append(value)
        value=body(raw);value['input'][1]['content'][0]['annotations']=[];bad.append(value)
        value=body(raw);value['input'][1]['type']='function_call';bad.append(value)
        value=body(raw);value['input'][0]['content']='earlier string';bad.append(value)
        value=body(raw);value['input'][0]['content'].append({'type':'input_text','text':'second part'});bad.append(value)
        value=body(raw);value['instructions']='x'*65537;bad.append(value)
        value=body(raw);value['input'][0]['content'][0]['text']='x'*65537;bad.append(value)
        value=body(raw);value['input'][0]['content']=[{'type':'input_image','image_url':'https://example.invalid/'}];bad.append(value)
        for index,value in enumerate(bad):
            with self.subTest(index=index),self.assertRaises(store.Refused):
                mailbox.validate_mailbox_body(value,raw)
        mailbox.validate_mailbox_body(good,raw)
        for raw in (b'[]',full_input()+b' ',b''):
            with self.assertRaises(store.Refused):mailbox.validate_mailbox_body(good,raw)

    def test_actual_original_input_carrier_preserves_body_and_existing_once_call_budget(self):
        with gateway() as (carrier,original,_,_):
            received=[]
            def transfer(encoded):received.append(encoded);return b'data: {}\n\n'
            with patch.object(carrier,'_transfer',side_effect=transfer):
                status,_=carrier.handle(frame(body(original.data)));self.assertEqual(status,200)
                status,_=carrier.handle(frame(body(original.data)));self.assertEqual(status,403)
            self.assertEqual(len(received),1);self.assertEqual(carrier.calls_used,1)
            self.assertEqual(json.loads(received[0])['input'][1]['content'][0]['text'].encode(),original.data)
            self.assertEqual(carrier.private_causes,())

    def test_changed_file_cancel_expiry_and_post_validation_change_refuse_before_transport(self):
        for change in ('name','cancel','cut','after-validation'):
            with self.subTest(change=change),gateway() as (carrier,original,work,cancel):
                def replace_input():
                    os.rename('mailbox-input.json','original.json',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                    work.create_file('mailbox-input.json',original.data,maximum=413136)
                native=mailbox.validate_mailbox_body
                def validate(value,raw):native(value,raw);replace_input()
                if change=='name':replace_input()
                elif change=='cancel':cancel.set()
                with patch.object(carrier,'_transfer',side_effect=AssertionError('no transport on refusal')), \
                        patch.object(mailbox,'validate_mailbox_body',side_effect=validate if change=='after-validation' else native), \
                        patch('harness_runtime_profile.time.monotonic',return_value=original.deadline+1 if change=='cut' else time.monotonic()):
                    status,response=carrier.handle(frame(body(original.data)))
                self.assertEqual(status,403);self.assertEqual(carrier.calls_used,0)
                self.assertEqual(json.loads(response),{'error':'original mailbox input refused'})
                self.assertEqual(len(carrier.private_causes),1)
                self.assertNotIn(str(carrier.private_causes[0]),json.dumps(carrier.receipts))

    def test_route_duplicate_oversize_and_other_fields_keep_generic_guards(self):
        with gateway() as (carrier,original,_,_):
            good=frame(body(original.data));changed=json.loads(good);changed['path']='/other'
            duplicate=b'{"version":1,'+good[1:]
            bad=[json.dumps(changed).encode(),duplicate,good+b' '*(mailbox.MAX_REQUEST_BYTES+1-len(good))]
            value=body(original.data);value['model']='other';bad.append(frame(value))
            value=body(original.data);value['max_output_tokens']=2049;bad.append(frame(value))
            with patch.object(carrier,'_transfer',side_effect=AssertionError('no transport on refusal')):
                for request in bad:
                    status,_=carrier.handle(request);self.assertEqual(status,403)
            self.assertEqual(carrier.calls_used,0)

    def test_fixed_policy_and_actual_input_required_before_runtime_query(self):
        with gateway() as (carrier,original,_,_):
            for policy,credential,data in (
                    (replace(carrier.policy,deadline=carrier.policy.deadline+.1),'synthetic-'+'a'*32,original),
                    (replace(carrier.policy,max_response_bytes=1024*1024),'synthetic-'+'a'*32,original),
                    (replace(carrier.policy,max_calls=2),'synthetic-'+'a'*32,original),
                    (replace(carrier.policy,max_request_bytes=65536),'synthetic-'+'a'*32,original),
                    (carrier.policy,'arbitrary-real-provider-key',original),
                    (carrier.policy,'synthetic-'+'a'*32,object())):
                with patch.object(broker.Broker,'__init__',side_effect=AssertionError('no runtime query')):
                    with self.assertRaises(store.Refused):mailbox.MailboxDiagnosticBroker(policy,credential,data)


if __name__=='__main__':unittest.main()
