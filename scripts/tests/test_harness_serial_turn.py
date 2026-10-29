"""Original serial turn over actual resources; controlled peers, no Node/VM grant.

Subjects: harness_guest_broker_turn.py, harness_serial_parent.py,
harness_guest_exchange.py, serial_call_source_probe.py.
"""
from contextlib import ExitStack
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import time
import traceback
import unittest

ROOT=Path(__file__).resolve().parents[2]
sys.path[:0]=[str(ROOT/'scripts'),str(ROOT/'scripts/tests')]
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_broker_turn import GuestBrokerTurn, CAPACITY_RESPONSE
from harness_inference_broker import response_frame
from harness_serial_parent import SerialGuestParent
import harness_private_store as store
from test_harness_guest_broker_inputs import sources
from test_harness_guest_broker_call import configure, send
from test_harness_guest_channel_response import drain
from test_harness_provider_credentials import frame
from test_harness_serial_call_routes import original_slots, assert_refused
from test_harness_serial_parent import message
from test_harness_serial_broker_worker import exact


def until(predicate, deadline):
    while not predicate():
        assert time.monotonic()<deadline,'controlled turn wait expired'
        threading.Event().wait(.005)


def response(inputs, expected, deadline):
    data=bytearray()
    def complete():
        data.extend(drain(inputs.guest._fifos['inference.in']))
        return len(data)>=len(expected)
    until(complete,deadline)
    assert data==expected,(data,expected)


def run_case(case):
    count=2 if case in ('two','capacity') else (0 if case in ('idle','idle-stop','no-grant','notice') else 1)
    with original_slots(control=True) as (startup,producers,node_write,node_read), \
            sources() as (value,_,_,_):
        configure(value)
        value.update(protocol=3,kind='prepare_guest_serial_broker')
        deadline=startup.startup_started+12
        parent=SerialGuestParent(startup,deadline=deadline)
        original_reader,original_event=parent._reader,parent.cancel
        controller=turn=None
        errors,statuses=[],[]
        try:
            with GuestBrokerInputs.from_serial_startup(json.dumps(value).encode(),startup,
                    deadline=deadline,cancel=parent.cancel.is_set) as inputs, ExitStack() as cleanup:
                turn=GuestBrokerTurn(inputs,parent)
                cleanup.callback(turn.close)
                assert not turn.exchanges and turn.exchange is None
                for action in (lambda:copy.copy(turn),lambda:turn.__init__(inputs,parent)):
                    try: action()
                    except (TypeError,AttributeError): pass
                    else: raise AssertionError('serial turn copied or reset')
                parent.arm_execution(inputs)
                if case!='no-grant':
                    node_write.write(message('execute_guest'))
                    assert parent.execution_available.wait(2)
                if count or case=='notice':
                    def node_peer():
                        try:
                            for sequence in range(1,(count if count else 1)+1):
                                size=int.from_bytes(exact(node_read,4,deadline),'big')
                                proposal=json.loads(exact(node_read,size,deadline))
                                assert proposal['protocol']==3 and proposal['sequence']==sequence
                                if case=='notice':
                                    node_write.write(message('guest_call_notice',sequence=sequence,
                                                             disposition='unknown'))
                                    return
                                producer,writer=producers[sequence-1]
                                child=subprocess.Popen([sys.executable,'-I','-B','-S',
                                    str(ROOT/'scripts/tests/serial_call_source_probe.py')],cwd=ROOT,
                                    stdin=producer,stdout=subprocess.PIPE,stderr=writer)
                                producer.close();writer.close()
                                try:
                                    output=child.communicate(timeout=6)[0]
                                    assert child.returncode==0,output
                                    statuses.append(child.returncode)
                                finally:
                                    if child.poll() is None: child.kill()
                                    child.communicate()
                                if case!='missing-consumed':
                                    node_write.write(message('source_consumed',sequence=sequence))
                        except BaseException as error:
                            errors.append(error)
                            node_write.close()
                    controller=threading.Thread(target=node_peer,name='controlled-serial-turn-node')
                    controller.start()
                if case=='no-grant':
                    assert_refused(turn.start)
                    assert turn._thread.ident is None and not parent._execution_taken
                    assert not turn.exchanges and startup._claimed==[False,False]
                else:
                    turn.start()
                    if case in ('idle','idle-stop'):
                        until(lambda:inputs._reader._reader_thread==turn._thread.ident,deadline)
                        if case=='idle-stop': turn.stop()
                    if case=='notice':
                        send(inputs,frame(inputs.profile))
                        until(lambda:turn.exchange is not None and turn.exchange.notice is not None,deadline)
                        turn.join()
                        assert turn.exchange.notice.disposition=='unknown'
                        assert not parent._retired and startup._claimed==[True,False]
                        assert inputs.reader.responses_written==0
                    else:
                        first_cut=None
                        for sequence in range(1,count+1):
                            send(inputs,frame(inputs.profile))
                            body=b'controlled slot '+str(sequence).encode()+b'\n'
                            response(inputs,response_frame(200,body),deadline)
                            if case=='missing-consumed':
                                until(lambda:turn.exchange.call.response_delivery is not None,deadline)
                                send(inputs,frame(inputs.profile))
                                threading.Event().wait(.05)
                                assert not parent._retired and startup._claimed==[True,False]
                                assert len(turn.exchanges)==1 and inputs.reader.frames_read==1
                                turn.stop()
                                break
                            until(lambda:len(parent._retired)==sequence,deadline)
                            if sequence==1: first_cut=turn.exchange.call._response_cut
                        if case=='capacity':
                            send(inputs,frame(inputs.profile))
                            response(inputs,CAPACITY_RESPONSE,deadline)
                        turn.join()
                        if case=='capacity':
                            assert inputs.reader.frames_read==3 and inputs.reader.responses_written==3
                        if case in ('missing-consumed','idle-stop'):
                            assert turn.error is not None and parent.cancel.is_set()
                        else:
                            if turn.error is not None:
                                traceback.print_exception(turn.error)
                                print({'parent_reason':parent.reason,'cancel':parent.cancel.is_set(),
                                       'remaining':deadline-time.monotonic(),
                                       'frames':inputs.reader.frames_read,
                                       'responses':inputs.reader.responses_written},flush=True)
                            assert turn.error is None,turn.error
                            assert not parent.cancel.is_set() and parent.reason is None
                            assert len(turn.exchanges)==count and len(parent._retired)==count
                            assert startup._claimed==([True,True] if count==2 else
                                                     [True,False] if count==1 else [False,False])
                            assert parent.next_sequence==(None if count==2 else count+1)
                            if count:
                                assert turn.exchanges[0].call._response_cut==first_cut
                        for exchange in turn.exchanges:
                            assert not exchange._closed and not exchange.call._closed
                            assert os.fstat(exchange.call._staged._body.fd)
                            exchange.call.response_delivery.require_original(exchange.call,exchange.reply,inputs.reader)
                assert not turn._thread.is_alive()
                assert parent._reader is original_reader and parent.cancel is original_event
                assert parent.deadline==deadline and inputs._reply_reader is None
                assert all(os.fstat(slot._reply._fd) for slot in startup._slots)
                if controller is not None:
                    controller.join(timeout=7)
                    assert not controller.is_alive() and not errors,errors
                assert statuses==[0]*count
                assert_refused(turn.start)
                retained=turn.exchanges
                turn.close()
                assert all(exchange._closed and exchange.call._closed for exchange in retained)
                assert all(os.fstat(slot._reply._fd) for slot in startup._slots)
                parent.close()
                return {'case':case,'sources_consumed':len(statuses),'retired':len(parent._retired),
                        'same_reader_event_cut':True,'actual_node_grant':False}
        finally:
            if turn is not None:
                turn.stop();turn.join()
            if controller is not None and controller.is_alive():
                node_write.close();controller.join(timeout=7)
                assert not controller.is_alive()
            parent.close()


class SerialTurnControls(unittest.TestCase):
    def test_actual_two_sources_idle_join_capacity_and_failed_transition_custody(self):
        for case in ('two','one','idle','idle-stop','capacity','missing-consumed','notice','no-grant'):
            with self.subTest(case=case):
                result=subprocess.run([sys.executable,'-I','-B','-S',__file__,'--child',case],
                                      cwd=ROOT,capture_output=True,timeout=25)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else: unittest.main()
