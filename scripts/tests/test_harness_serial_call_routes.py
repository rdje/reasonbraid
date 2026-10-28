"""Actual startup slots/Calls/source probes, no original Node/provider/VM grant.

Subjects: harness_serial_startup.py, harness_guest_broker_call.py,
harness_guest_broker_response.py, harness_guest_input_sender.py,
serial_call_source_probe.py.
"""
import array
from contextlib import contextmanager, ExitStack
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import unittest

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
from harness_guest_broker_call import GuestBrokerCall
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_input_sender import GuestInputSender
from harness_inference_broker import response_frame
import harness_private_store as store
import harness_serial_control as serial_control
import harness_guest_call as legacy_call
from harness_serial_startup import SerialStartup, BOOTSTRAP
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import sources
from test_harness_provider_credentials import frame
from test_harness_guest_channel_response import drain


@contextmanager
def original_slots(*, control=False):
    saved=os.dup(0)
    startup=None
    try:
        with ExitStack() as held:
            bootstrap,stdin=socket.socketpair()
            held.enter_context(bootstrap);held.enter_context(stdin)
            read,write=os.pipe()
            incoming=held.enter_context(os.fdopen(read,'rb',buffering=0))
            node_write=held.enter_context(os.fdopen(write,'wb',buffering=0))
            read,write=os.pipe()
            node_read=held.enter_context(os.fdopen(read,'rb',buffering=0))
            outgoing=held.enter_context(os.fdopen(write,'wb',buffering=0))
            rights=[incoming.fileno(),outgoing.fileno()]
            producers=[]
            for _ in range(2):
                publisher,producer=socket.socketpair()
                held.enter_context(publisher);held.enter_context(producer)
                publisher.setblocking(False)
                read,write=os.pipe()
                reply=held.enter_context(os.fdopen(read,'rb',buffering=0))
                writer=held.enter_context(os.fdopen(write,'wb',buffering=0))
                os.set_blocking(read,False);os.set_blocking(write,False)
                rights.extend((publisher.fileno(),read))
                producers.append((producer,writer))
            for item in (incoming,node_write,node_read,outgoing): os.set_blocking(item.fileno(),False)
            os.dup2(stdin.fileno(),0,inheritable=True)
            bootstrap.sendmsg([BOOTSTRAP+b'\x02'],[(socket.SOL_SOCKET,socket.SCM_RIGHTS,
                                                 array.array('i',rights))])
            bootstrap.shutdown(socket.SHUT_WR)
            startup=SerialStartup.from_stdio()
            try: yield (startup,producers,node_write,node_read) if control else (startup,producers)
            finally: startup.finish()
    finally:
        os.dup2(saved,0)
        os.close(saved)


def assert_refused(operation):
    try: operation()
    except store.Refused: return
    raise AssertionError('expected original route refusal')


def run_case(case):
    with original_slots() as (startup,producers), sources() as (value,_,_,_):
        configure(value)
        value.update(protocol=3,kind='prepare_guest_serial_broker')
        cancel=threading.Event()
        with GuestBrokerInputs.from_serial_startup(json.dumps(value).encode(),startup,
                deadline=startup.startup_started+12,cancel=cancel.is_set) as inputs, ExitStack() as calls:
            assert inputs._reply_reader is None
            send(inputs,b'not JSON' if case=='bad-frame' else frame(inputs.profile))
            if case=='bad-frame':
                assert_refused(lambda:GuestBrokerCall(inputs,1))
                assert cancel.is_set() and startup._stopped and startup._claimed==[True,False]
                assert all(os.fstat(slot._reply._fd) for slot in startup._slots)
                return {'case':case,'refused':True,'no_source_child':True}
            first=calls.enter_context(GuestBrokerCall(inputs,1))
            first_reader=first._reply_reader
            first_bridge=first._source_slot._bridge
            assert first_reader is startup._slots[0]._reply and inputs._reply_reader is None
            proposal=first.offer_frame()
            assert serial_control.parse_offer(proposal[4:]).sequence==1
            assert_refused(lambda:legacy_call.parse_offer(proposal[4:]))
            notice={'protocol':3,'kind':'guest_call_notice','scope_id':value['scope_id'],
                    'sequence':1,'disposition':'unknown'}
            assert first.parse_notice(json.dumps(notice).encode()).disposition=='unknown'
            notice['protocol']=2
            assert_refused(lambda:first.parse_notice(json.dumps(notice).encode()))
            assert not cancel.is_set()  # Parsing labels consumes no original notice.
            if case=='repeat':
                frames=inputs.reader.frames_read
                assert_refused(lambda:GuestBrokerCall(inputs,1))
                assert inputs.reader.frames_read==frames and startup._claimed==[True,False]
                assert cancel.is_set() and startup._stopped
                assert first._reply_reader is first_reader and os.fstat(first_reader._fd)
                return {'case':case,'refused':True,'no_source_child':True}
            other,peer=socket.socketpair()
            try:
                assert_refused(lambda:GuestInputSender(first,other))
                assert not first._input_export_attempted and not cancel.is_set()
            finally:
                other.close();peer.close()
            records=[]
            first_cut=None
            for sequence in (1,2):
                if sequence==1: call=first
                else:
                    send(inputs,frame(inputs.profile))
                    call=calls.enter_context(GuestBrokerCall(inputs,2))
                    assert call._reply_reader is not first_reader
                    assert first._reply_reader is first_reader and first._source_slot._bridge is first_bridge
                producer,writer=producers[sequence-1]
                child=subprocess.Popen([sys.executable,'-I','-B','-S',
                    str(ROOT/'scripts/tests/serial_call_source_probe.py')],cwd=ROOT,
                    stdin=producer,stdout=subprocess.PIPE,stderr=writer)
                producer.close();writer.close()  # Only after actual Child owns moved roles.
                try:
                    sender=GuestInputSender(call,call._source_slot._bridge)
                    sender.publish()
                    reply=call.receive_response()
                    if sequence==1: first_cut=first._response_cut
                    diagnostics=child.communicate(timeout=6)[0]
                    assert child.returncode==0,diagnostics
                finally:
                    if child.poll() is None: child.kill()
                    child.communicate()
                body=b'controlled slot '+str(sequence).encode()+b'\n'
                assert reply.body_for(call)==body
                assert inputs._reply_reader is None and not cancel.is_set()
                assert inputs.reader.write_response(reply) is None
                delivery=call.response_delivery
                delivery.require_original(call,reply,inputs.reader)
                assert drain(inputs.guest._fifos['inference.in'])==response_frame(200,body)
                records.append((call,reply,delivery))
            assert startup._claimed==[True,True] and inputs.reader.responses_written==2
            assert first._reply_reader is first_reader and first._source_slot._bridge is first_bridge
            assert first._response_cut==first_cut and first_cut is not None
            assert first_cut < records[1][0]._response_cut <= inputs._deadline
            first.check_preparation()  # Its consumed source socket is not a new live route.
            assert os.fstat(first_reader._fd)
            records[0][2].require_original(first,records[0][1],inputs.reader)
            assert_refused(lambda:records[0][1].body_for(records[1][0]))
            assert all(not call._closed for call,_,_ in records)
            return {'case':case,'calls':2,'local_deliveries':2,'root_reply_unchanged':True,
                    'original_bindings_retained':True,'controlled_source_children':2}


class SerialCallRouteControls(unittest.TestCase):
    def test_actual_separate_slots_calls_replies_and_failed_claim_custody(self):
        for case in ('two','repeat','bad-frame'):
            with self.subTest(case=case):
                result=subprocess.run([sys.executable,'-I','-B','-S',__file__,'--child',case],
                                      cwd=ROOT,capture_output=True,timeout=15)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else:
        unittest.main()
