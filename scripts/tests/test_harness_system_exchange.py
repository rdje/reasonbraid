"""Actual system parent/control/Call/source/reply/FIFO; VM/runtime simulated.

Subjects: harness_system_serial_parent.py, harness_system_exchange.py,
harness_system_broker_call.py. Peer protocol frames are DATA, not Node grants.
"""
from contextlib import contextmanager, ExitStack
import copy
import json
import os
from pathlib import Path
import pickle
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT/'scripts'), str(ROOT/'scripts/tests')]
from harness_control_reader import finish_flow
from harness_guest_exchange import GuestCallExchange
from harness_guest_notice import GuestCallNotice
from harness_guest_task_wire import receive_task_input
from harness_inference_broker import response_frame
import harness_private_store as store
from harness_serial_control import parse_offer
from harness_serial_startup import SerialStartup
from harness_system_broker_inputs import SystemBrokerInputs
from harness_system_broker_response import SystemCallReply, write_response
from harness_system_exchange import SystemCallExchange
from harness_system_input_sender import SystemInputSender
from harness_system_serial_parent import SystemSerialParent
from probe_harness_task_input import samples
from test_harness_guest_channel_response import drain
from test_harness_guest_task_wire import records, frame as task_frame, SCOPE
from test_harness_provider_credentials import frame as request_frame
from test_harness_serial_broker_worker import roles, exact
from test_harness_system_broker import sources, refuse
from test_harness_system_broker_response import BODY, wire, immutable


def packet(kind, *, scope=SCOPE, **fields):
    data = json.dumps({'protocol':3,'kind':kind,'scope_id':scope,**fields},separators=(',',':')).encode()
    return len(data).to_bytes(4,'big')+data


@contextmanager
def original():
    saved = os.dup(0)
    startup = parent = None
    try:
        with roles() as (bootstrap, writer, reader, peer, reply_writer, publish), sources() as (value, _, _):
            value['lifetime_ms'] = 8000
            os.dup2(bootstrap.fileno(),0,inheritable=True)
            publish()
            startup = SerialStartup.from_stdio()
            data = b''.join(task_frame(row) for row in records(samples()['simple']))
            assert writer.write(data) == len(data)
            cut = startup.startup_started+8
            receive_task_input(startup,SCOPE,deadline=cut,cancel=threading.Event().is_set)
            parent = SystemSerialParent(startup,deadline=cut)
            with SystemBrokerInputs.from_task_startup(json.dumps(value).encode(),startup,
                    deadline=cut,cancel=parent.cancel.is_set) as inputs:
                raw = request_frame(inputs.profile)
                os.write(inputs.guest._fifos['inference.out'],b'RBINF1 '+str(len(raw)).encode()+b'\n'+raw)
                yield inputs,parent,startup,writer,reader,peer,reply_writer
    finally:
        cause = sys.exception()
        try:
            if parent is not None:
                finish_flow(parent,parent.channel,cause)
        finally:
            try:
                if startup is not None:
                    startup.finish()
            finally:
                os.dup2(saved,0)
                os.close(saved)


def grant(parent, inputs, writer, *, fragmented=False, scope=SCOPE, duplicate=False):
    parent.arm_execution(inputs)
    frame = packet('execute_guest',scope=scope)
    if fragmented:
        assert writer.write(frame[:1]) == 1
        time.sleep(.01)
        frame = frame[1:]
    if duplicate:
        frame += packet('execute_guest',scope=scope)
    assert writer.write(frame) == len(frame)
    if scope == SCOPE and not duplicate:
        assert parent.execution_available.wait(1)
        parent.take_execution(inputs)
    else:
        assert parent.cancel.wait(1)


def run_case(case):
    key_opens = []
    def audit(event,args):
        if event=='open' and isinstance(args[0],(str,bytes)) and os.fsdecode(args[0]).split('/')[-1]=='api-key.json':
            key_opens.append(True)
            raise AssertionError('system exchange opened a credential')
    sys.addaudithook(audit)
    with original() as (inputs,parent,startup,writer,reader,peer,reply_writer):
        root_fds = (startup._slots[0]._bridge.fileno(),startup._slots[0]._reply._fd,parent.channel.fileno())
        if case == 'foreign':
            for action in (lambda:SystemCallExchange(object(),parent),
                           lambda:SystemCallExchange(inputs,object()),
                           lambda:GuestCallExchange(inputs,parent)):
                refuse(action)
            assert not parent.cancel.is_set() and inputs.reader._frames == 0
        if case in ('before-grant','early-data','bad-grant','duplicate-grant','take-twice'):
            if case == 'before-grant':
                refuse(lambda:SystemCallExchange(inputs,parent))
                assert not parent.cancel.is_set() and inputs.reader._frames == 0
            elif case == 'early-data':
                data=packet('source_consumed',sequence=1)
                assert writer.write(data)==len(data)
                assert parent.cancel.wait(1) and parent.reason=='unexpected_input'
            elif case in ('bad-grant','duplicate-grant'):
                grant(parent,inputs,writer,scope='foreign' if case=='bad-grant' else SCOPE,
                      duplicate=case=='duplicate-grant')
            else:
                grant(parent,inputs,writer)
                refuse(lambda:parent.take_execution(inputs))
                assert parent.cancel.is_set()
            assert parent.next_sequence==1 and not parent._retired
            assert all(os.fstat(fd).st_ino>0 for fd in root_fds)
            return {'case':case,'retired':0,'provider_calls':0,'vm_starts':0}
        grant(parent,inputs,writer,fragmented=case=='fragmented-grant')
        exchange = SystemCallExchange(inputs,parent)
        call = exchange.call
        held = (call._staged._work.fd,call._staged._body.fd,inputs.profile.fd)
        assert not call._publication_attempted and not call._input_export_attempted
        assert parent._call is None
        for action in (lambda:copy.copy(exchange),lambda:copy.deepcopy(exchange),lambda:pickle.dumps(exchange),
                       lambda:setattr(exchange,'_call',object())):
            try:
                action()
            except (TypeError,AttributeError):
                pass
            else:
                raise AssertionError('system exchange ownership escaped')
        peer_errors = []
        observed = []
        primary=OSError('controlled original system export failure')
        cleanup=OSError('controlled original bridge stop failure')
        native_close=SystemInputSender.close
        def node_peer():
            try:
                size=int.from_bytes(exact(reader,4,inputs._deadline),'big')
                offer=parse_offer(exact(reader,size,inputs._deadline))
                assert offer.scope_id==SCOPE and offer.sequence==1
                observed.append(offer)
                if case.startswith('notice-'):
                    data=packet('guest_call_notice',sequence=1,disposition=case.split('-',1)[1])
                elif case in ('failure','failure-cleanup','publication-repeat'):
                    return
                else:
                    data=packet('source_consumed',scope='foreign' if case=='wrong-consumed' else SCOPE,sequence=1)
                    if case=='duplicate-consumed':
                        data+=data
                assert writer.write(data)==len(data)
                if case.startswith('notice-'):
                    assert parent.available.wait(1)
            except BaseException as error:
                peer_errors.append(error)
            finally:
                reply_writer.close()
        if not case.startswith('notice-'):
            data=wire(call)
            assert reply_writer.write(data)==len(data)
        thread=threading.Thread(target=node_peer)
        thread.start()
        caught = result = None
        try:
            with ExitStack() as patches:
                if case in ('failure','failure-cleanup'):
                    patches.enter_context(patch.object(SystemInputSender,'publish',side_effect=primary))
                if case=='failure-cleanup':
                    def close(owner):
                        native_close(owner)
                        raise cleanup
                    patches.enter_context(patch.object(SystemInputSender,'close',new=close))
                if case=='publication-repeat':
                    parent.arm_notice(call)
                    call.publish()
                    refuse(call.publish)
                else:
                    try:
                        result=exchange.receive_response()
                    except BaseException as error:
                        caught=error
        finally:
            thread.join(2)
        assert not thread.is_alive() and not peer_errors,peer_errors
        assert len(observed)==1
        assert all(os.fstat(fd).st_ino>0 for fd in held)
        if case in ('failure','failure-cleanup'):
            assert exchange.error is caught
            if case=='failure':
                assert caught is primary
            else:
                assert isinstance(caught,BaseExceptionGroup) and caught.exceptions==(primary,cleanup)
            assert parent.reader_closed and parent.cancel.is_set()
            assert exchange.reply is None and not call._closed
        elif case=='publication-repeat':
            assert call._publication_attempted and not call._input_export_attempted
            assert parent.cancel.is_set() and not parent.errors
            parent.channel.check()  # Original live reader owner stays usable until join.
        elif case in ('wrong-consumed','duplicate-consumed'):
            assert caught is not None and parent.cancel.is_set()
            assert parent.next_sequence==1 and not parent._retired
        elif case.startswith('notice-'):
            assert caught is None and type(result) is GuestCallNotice
            assert result.disposition==case.split('-',1)[1] and exchange.notice is result
            assert parent.cancel.is_set() and parent.reason=='call_notice'
            assert not call._closed and parent.next_sequence==1 and not parent._retired
        else:
            assert caught is None and type(result) is SystemCallReply,repr(caught)
            assert result.body_for(call)==BODY and exchange.reply is result
            assert parent.source_consumed_available.wait(1)
            assert parent.source_consumed_for(call).sequence==1 and parent.next_sequence==1
            assert not parent._retired and call.response_delivery is None
            if case=='retire-early':
                refuse(lambda:parent.retire_success(exchange))
                assert parent.cancel.is_set() and parent.next_sequence==1 and not parent._retired
            else:
                delivery=write_response(inputs.reader,result)
                assert drain(inputs.guest._fifos['inference.in'])==response_frame(200,BODY)
                parent.retire_success(exchange)
                assert parent._retired[0][0] is exchange and len(parent._retired)==1
                assert parent.next_sequence is None and parent._call is None
                delivery.require_original(call,result,inputs.reader)
                # Retirement grants no capacity reset or caller-selected sequence.
                refuse(lambda:SystemCallExchange(inputs,parent))
                assert not parent.cancel.is_set()
        assert all(os.fstat(fd).st_ino>0 for fd in root_fds)
        exchange.close()
        assert call._closed
        if exchange.reply is not None:
            assert exchange.reply.body_for(call)==BODY
        assert not key_opens
        return {'case':case,'retired':len(parent._retired),'call_frames':len(observed),
                'cancelled':parent.cancel.is_set(),'provider_calls':0,'vm_starts':0}


class SystemExchangeControls(unittest.TestCase):
    def test_actual_original_system_parent_exchange_order_and_retention(self):
        for case in ('valid','fragmented-grant','foreign','before-grant','bad-grant','duplicate-grant',
                     'take-twice','early-data','notice-refused','notice-unknown','wrong-consumed',
                     'duplicate-consumed','retire-early','failure','failure-cleanup','publication-repeat'):
            with self.subTest(case=case):
                result=subprocess.run([sys.executable,'-I','-B','-S',__file__,'--case',case],
                                      cwd=ROOT,capture_output=True,timeout=15)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--case':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else:
        unittest.main()
