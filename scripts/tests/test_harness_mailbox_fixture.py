"""Actual local full-response transport and consumed native fixture lifetime."""
import json
import os
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_inference_broker as broker
import harness_mailbox_fixture as fixture
from harness_mailbox_input import MailboxInput
import harness_mailbox_provider as carrier
import harness_private_store as store
from probe_harness_guest import host_positive
from probe_harness_startup import response_stream
from test_harness_mailbox_input import private_work,sample,encode


class MailboxFixtureControls(unittest.TestCase):
    def test_exact_full_escaped_answer_fits_dedicated_bound_and_remains_valid_json(self):
        answer='\x01'*65536
        response=fixture.full_response(answer)
        self.assertEqual(len(response),1181558)
        self.assertGreater(len(response),1048576)
        self.assertLessEqual(len(response),carrier.MAX_RESPONSE_BYTES)
        events=[broker.strict_json(line[6:]) for line in response.splitlines() if line.startswith(b'data: ')]
        self.assertEqual(events[3]['delta'],answer)
        self.assertEqual(events[4]['item']['content'][0]['text'],answer)
        self.assertEqual(events[5]['response']['output'][0]['content'][0]['text'],answer)
        special='"\\\n雪 $(literal) `literal`'
        self.assertEqual(json.loads(fixture.full_response(special).split(b'data: ')[4].splitlines()[0])['delta'],special)
        with self.assertRaises(ValueError):response_stream(answer=answer) # Old helper bound unchanged.
        for bad in ('','x'*65537,'a\0b','\ud800',None,b'answer'):
            with self.assertRaises(store.Refused):fixture.full_response(bad)
        with patch.object(fixture,'response_stream',return_value=b'changed template'):
            with self.assertRaises(store.Refused):fixture.full_response('answer')

    def test_actual_full_source_and_full_response_through_owned_synthetic_curl(self):
        raw=encode(sample())+b' '*10;answer='\x01'*65536
        with private_work() as work,MailboxInput(work,raw,deadline=time.monotonic()+10,cancel=lambda:False) as original:
            with fixture.provider_fixture(work,'synthetic-'+'b'*32,answer,deadline=original.deadline) as (endpoint,state):
                self.assertTrue(host_positive(state['port'],'before'))
                policy=broker.Policy(endpoint,carrier.MODEL,original.deadline,max_response_bytes=carrier.MAX_RESPONSE_BYTES)
                gateway=carrier.MailboxDiagnosticBroker(policy,'synthetic-'+'b'*32,original)
                body={'model':carrier.MODEL,'store':False,'stream':True,'input':[
                    {'role':'user','content':[{'type':'input_text','text':raw.decode()}]}]}
                request=json.dumps({'version':1,'method':'POST','path':'/v1/responses','body':body}).encode()
                status,response=gateway.handle(request)
                self.assertEqual(status,200);self.assertEqual(response,fixture.full_response(answer))
                self.assertEqual(gateway.calls_used,1);self.assertEqual(gateway.private_causes,())
                self.assertEqual(len(state['requests']),1)
                observed=state['requests'][0]
                self.assertTrue(observed['auth_matches']);self.assertFalse(observed['credential_in_body'])
                evidence=work.read_file('provider-request-0.json',maximum=carrier.MAX_REQUEST_BYTES)
                self.assertEqual(json.loads(evidence)['input'][0]['content'][0]['text'].encode(),raw)
                self.assertTrue(host_positive(state['port'],'after'));original.check()
            self.assertTrue(state['all_threads_consumed']);self.assertTrue(state['all_socket_fds_closed'])
            self.assertEqual(state['host_requests'],['/positive-before','/positive-after'])
            os.fstat(work.fd);original.check()

    def test_body_failure_keeps_actual_borrowed_work_until_thread_and_socket_close(self):
        failure=OSError('original controlled fixture body failure')
        with private_work() as work:
            with self.assertRaises(OSError) as caught:
                with fixture.provider_fixture(work,'synthetic-'+'b'*32,'answer',deadline=time.monotonic()+3) as (_,state):
                    raise failure
            self.assertIs(caught.exception,failure)
            self.assertTrue(state['all_threads_consumed']);self.assertTrue(state['all_socket_fds_closed'])
            os.fstat(work.fd)

    def test_join_interruption_is_retained_until_actual_native_join_and_socket_cleanup(self):
        failure=KeyboardInterrupt('controlled original fixture join interruption')
        native=threading.Thread.join;calls=0
        def join(thread,*args,**kwargs):
            nonlocal calls
            calls+=1
            if calls==1:raise failure
            return native(thread,*args,**kwargs)
        with private_work() as work:
            with self.assertRaises(KeyboardInterrupt) as caught:
                with patch.object(threading.Thread,'join',autospec=True,side_effect=join):
                    with fixture.provider_fixture(work,'synthetic-'+'b'*32,'answer',deadline=time.monotonic()+3) as (_,state):
                        os.fstat(work.fd)
            self.assertIs(caught.exception,failure)
            self.assertTrue(state['all_threads_consumed']);self.assertTrue(state['all_socket_fds_closed'])
            os.fstat(work.fd)

    def test_invalid_input_or_expired_cut_refuses_before_socket_creation(self):
        with private_work() as work:
            for credential,answer,deadline in [('wrong','answer',time.monotonic()+3),
                    ('synthetic-'+'b'*32,'',time.monotonic()+3),
                    ('synthetic-'+'b'*32,'answer',time.monotonic()-1),
                    ('synthetic-'+'b'*32,'answer',float('inf'))]:
                with patch.object(fixture,'HTTPServer',side_effect=AssertionError('no socket')):
                    with self.assertRaises(store.Refused):
                        with fixture.provider_fixture(work,credential,answer,deadline=deadline):pass


if __name__=='__main__':unittest.main()
