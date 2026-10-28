"""Actual serial exchanges/delivery with controlled source lifecycle, no Node grant.

Subjects: harness_serial_parent.py, harness_guest_exchange.py,
harness_guest_channel_response.py, serial_call_source_probe.py.
"""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import time
import unittest

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_exchange import GuestCallExchange
from harness_inference_broker import response_frame
from harness_serial_parent import SerialGuestParent
from test_harness_guest_broker_inputs import sources
from test_harness_guest_broker_call import configure, send
from test_harness_provider_credentials import frame
from test_harness_guest_channel_response import drain
from test_harness_serial_call_routes import original_slots, assert_refused
from test_harness_serial_parent import message
from test_harness_serial_broker_worker import exact


def run_case(case):
    count=2 if case=='two' else 1
    with original_slots(control=True) as (startup,producers,node_write,node_read), \
            sources() as (value,_,_,_):
        configure(value)
        value.update(protocol=3,kind='prepare_guest_serial_broker')
        deadline=startup.startup_started+12
        parent=SerialGuestParent(startup,deadline=deadline)
        reader=parent._reader
        event=parent.cancel
        errors=[]
        controller=None
        try:
            with GuestBrokerInputs.from_serial_startup(json.dumps(value).encode(),startup,
                    deadline=deadline,cancel=parent.cancel.is_set) as inputs, ExitStack() as retained:
                parent.arm_execution(inputs)
                node_write.write(message('execute_guest'))
                assert parent.execution_available.wait(2)
                parent.take_execution(inputs)
                source_status=[]
                def node_peer():
                    try:
                        for sequence in range(1,count+1):
                            size=int.from_bytes(exact(node_read,4,deadline),'big')
                            proposal=json.loads(exact(node_read,size,deadline))
                            assert proposal['protocol']==3 and proposal['sequence']==sequence
                            producer,writer=producers[sequence-1]
                            child=subprocess.Popen([sys.executable,'-I','-B','-S',
                                str(ROOT/'scripts/tests/serial_call_source_probe.py')],cwd=ROOT,
                                stdin=producer,stdout=subprocess.PIPE,stderr=writer)
                            producer.close();writer.close()
                            try:
                                output=child.communicate(timeout=6)[0]
                                assert child.returncode==0,output
                                source_status.append(child.returncode)
                            finally:
                                if child.poll() is None: child.kill()
                                child.communicate()
                            if case!='missing-consumed':
                                data=message('source_consumed',sequence=sequence)
                                assert node_write.write(data)==len(data)
                    except BaseException as error:
                        errors.append(error)
                        node_write.close()
                controller=threading.Thread(target=node_peer,name='controlled-serial-node-peer')
                controller.start()
                exchanges=[]
                first_cut=None
                for sequence in range(1,count+1):
                    assert parent.next_sequence==sequence and not parent.cancel.is_set()
                    send(inputs,frame(inputs.profile))
                    exchange=GuestCallExchange(inputs,parent)
                    retained.callback(exchange.close)
                    exchanges.append(exchange)
                    assert exchange.call._sequence==sequence
                    assert exchange._source._channel is startup._slots[sequence-1]._bridge
                    reply=exchange.receive_response()
                    assert reply is exchange.reply and exchange.notice is None and exchange.error is None
                    if sequence==1: first_cut=exchange.call._response_cut
                    body=b'controlled slot '+str(sequence).encode()+b'\n'
                    assert reply.body_for(exchange.call)==body
                    if case!='missing-consumed':
                        assert parent.source_consumed_available.wait(2)
                        consumed=parent.source_consumed_for(exchange.call)
                        assert consumed.sequence==sequence
                    if case=='missing-delivery':
                        assert_refused(lambda:parent.retire_success(exchange))
                        assert parent.cancel.is_set() and parent.next_sequence==1
                        assert parent._retired==[] and exchange.call.response_delivery is None
                        break
                    assert inputs.reader.write_response(reply) is None
                    assert drain(inputs.guest._fifos['inference.in'])==response_frame(200,body)
                    delivery=exchange.call.response_delivery
                    delivery.require_original(exchange.call,reply,inputs.reader)
                    if case=='missing-consumed':
                        assert_refused(lambda:parent.retire_success(exchange))
                        assert parent.cancel.is_set() and parent.next_sequence==1 and parent._retired==[]
                        break
                    parent.retire_success(exchange)
                    assert parent._retired[-1]==(exchange,consumed) and not exchange._closed
                    assert not exchange.call._closed and os.fstat(exchange.call._staged._body.fd)
                    assert parent._reader is reader and parent.cancel is event and parent.deadline==deadline
                    assert parent._call is None and parent._consumed is None
                    assert not parent.available.is_set() and not parent.source_consumed_available.is_set()
                    assert inputs._reply_reader is None
                    if case=='duplicate':
                        assert_refused(lambda:parent.retire_success(exchange))
                        assert parent.cancel.is_set() and parent.next_sequence==2
                        assert parent._retired==[(exchange,consumed)] and startup._claimed==[True,False]
                        break
                controller.join(timeout=7)
                assert not controller.is_alive() and not errors,errors
                assert source_status==[0]*count
                assert parent._reader is reader and parent.cancel is event and parent.deadline==deadline
                if case=='two':
                    assert parent.next_sequence is None and len(parent._retired)==2
                    assert not parent.cancel.is_set() and parent.reason is None
                    assert startup._claimed==[True,True] and inputs.reader.responses_written==2
                    assert exchanges[0].call._response_cut==first_cut
                    assert exchanges[0].call._reply_reader is not exchanges[1].call._reply_reader
                    before=inputs.reader.frames_read
                    assert_refused(lambda:GuestCallExchange(inputs,parent))
                    assert inputs.reader.frames_read==before and not parent.cancel.is_set()
                    for exchange in exchanges:
                        exchange.call.response_delivery.require_original(exchange.call,exchange.reply,inputs.reader)
                        assert os.fstat(exchange.call._reply_reader._fd)
                else:
                    assert startup._claimed==[True,False]
                    assert exchanges[0].reply is not None and not exchanges[0]._closed
                    assert os.fstat(exchanges[0].call._staged._body.fd)
                parent.close()
                assert parent.reader_closed
                return {'case':case,'controlled_sources_consumed':len(source_status),
                        'retired':len(parent._retired),'same_root_reader_event_cut':True,
                        'old_exchanges_held':True,'active_node_grant':False}
        finally:
            if controller is not None and controller.is_alive():
                node_write.close()
                controller.join(timeout=7)
                assert not controller.is_alive(),'controlled source owner still running'
            parent.close()


class SerialRetirementControls(unittest.TestCase):
    def test_actual_original_delivery_and_received_source_data_retire_only_matching_exchange(self):
        for case in ('two','missing-delivery','missing-consumed','duplicate'):
            with self.subTest(case=case):
                result=subprocess.run([sys.executable,'-I','-B','-S',__file__,'--child',case],
                                      cwd=ROOT,capture_output=True,timeout=20)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else: unittest.main()
