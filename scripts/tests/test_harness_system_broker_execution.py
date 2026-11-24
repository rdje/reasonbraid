"""Actual system control/slots/FIFO/broker threads with a simulated VM producer.

Subjects: harness_system_broker_execution.py, harness_system_broker_turn.py.
No actual Node admission, provider request or VM process is qualified here.
"""
from contextlib import contextmanager, ExitStack
import copy
import io
import json
import os
from pathlib import Path
import pickle
import select
import signal
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[2]
sys.path[:0]=[str(ROOT/'scripts'),str(ROOT/'scripts/tests')]
from harness_control_reader import finish_flow
from harness_guest_broker_execution import GuestBrokerExecution
from harness_guest_task_wire import receive_task_input
from harness_guest_task_answer_wire import parse_chunk
from harness_inference_broker import response_frame
import harness_guest_session as session
import harness_monitored_worker as monitor
import harness_private_store as store
import harness_runtime_dependencies as runtime
from harness_system_broker_execution import SystemBrokerExecution
from harness_system_broker_inputs import SystemBrokerInputs
from harness_system_broker_turn import SystemBrokerTurn, CAPACITY_RESPONSE
from harness_system_serial_parent import SystemSerialParent
from probe_harness_task_input import samples
from test_harness_guest_execution import report
from test_harness_guest_task_answer import console,events
from test_harness_guest_task_wire import records,frame as task_frame,SCOPE
from test_harness_provider_credentials import frame as request_frame
from test_harness_serial_call_routes import original_slots
from test_harness_serial_execution import _peer_exact,_FixturePeerStopped
from test_harness_system_broker import sources,refuse
from test_harness_system_broker_response import wire
from test_harness_system_exchange import packet
from test_harness_system_worker_session import group_contains

ANSWER=b'bounded system answer'


@contextmanager
def original():
    with original_slots(control=True) as (startup,peers,node_write,node_read),sources() as (value,_,_):
        value['lifetime_ms']=12000
        cut=startup.startup_started+12
        data=b''.join(task_frame(row) for row in records(samples()['simple']))
        assert node_write.write(data)==len(data)
        receive_task_input(startup,SCOPE,deadline=cut,cancel=threading.Event().is_set)
        parent=SystemSerialParent(startup,deadline=cut)
        inputs=None
        try:
            inputs=SystemBrokerInputs.from_task_startup(json.dumps(value).encode(),startup,
                deadline=cut,cancel=parent.cancel.is_set)
            yield inputs,parent,startup,peers,node_write,node_read
        finally:
            try:
                finish_flow(parent,parent.channel,sys.exception())
            finally:
                if inputs is not None:
                    inputs.close()


def fifo_exact(fd,size,inputs):
    data=bytearray()
    while len(data)<size:
        inputs._guard()
        remaining=inputs._deadline-time.monotonic()
        assert remaining>0
        if not select.select([fd],[],[],min(.05,remaining))[0]:
            continue
        part=os.read(fd,size-len(data))
        assert part
        data.extend(part)
    return bytes(data)


def run_case(case):
    key_opens=[]
    def audit(event,args):
        if event=='open' and isinstance(args[0],(str,bytes)) and os.fsdecode(args[0]).split('/')[-1]=='api-key.json':
            key_opens.append(True)
            raise AssertionError('system broker execution opened a credential')
    sys.addaudithook(audit)
    saved_handler=signal.signal(signal.SIGINT,signal.default_int_handler)
    try:
        return actor(case,key_opens)
    finally:
        signal.signal(signal.SIGINT,saved_handler)


def actor(case,key_opens):
    with original() as (inputs,parent,startup,peers,node_write,node_read):
        execution=SystemBrokerExecution(inputs,parent)
        guest=inputs._guest
        refuse(execution._execute_vm)
        refuse(lambda:GuestBrokerExecution._execute_vm(execution))
        assert not guest._used and not execution.turn._attempted
        for action in (lambda:copy.copy(execution),lambda:copy.deepcopy(execution),
                       lambda:pickle.dumps(execution),lambda:setattr(execution,'_attempted',False)):
            try:
                action()
            except (TypeError,AttributeError):
                pass
            else:
                raise AssertionError('system execution ownership escaped')
        parent.arm_execution(inputs)
        if case!='no-grant':
            data=packet('execute_guest')
            assert node_write.write(data)==len(data) and parent.execution_available.wait(1)
        count=2 if case in ('two','capacity','partial-denial') else 0 if case in (
            'zero','no-grant','start-refused','after-start-error','vm-error','vm-close-error','bad-request') else 1
        successful=case in ('one','two','capacity','partial-denial','final-guard')
        peer_errors=[]
        observations=[]
        flow_finished=threading.Event()
        release_guard=threading.Event()
        partial_phase=threading.Event()
        partial_read=threading.Event()
        read_tail=bytearray()
        producer_error=RuntimeError('controlled original VM producer failure')
        close_error=OSError('controlled original VM source close failure')
        start_error=InterruptedError('controlled after-native broker start failure')
        class Child:
            returncode=None
            stdout,stderr=io.BytesIO(),io.BytesIO()
        child=Child()
        pending=monitor.CleanupPending(child,{'outcome':'cleanup_unknown'})
        held=(inputs._profile.fd,guest._work.fd,*guest._fifos.values(),*guest._images.pass_fds)
        original_cut=inputs._deadline
        reaped=[]
        def node_peer():
            try:
                for sequence in range(1,count+1):
                    size=int.from_bytes(_peer_exact(node_read,4,original_cut,flow_finished),'big')
                    offer=json.loads(_peer_exact(node_read,size,original_cut,flow_finished))
                    assert offer['protocol']==3 and offer['kind']=='guest_call' and offer['sequence']==sequence
                    call=execution.turn.exchanges[sequence-1].call
                    assert call._source_slot is startup._slots[sequence-1]
                    body=b'system-reply-'+str(sequence).encode()
                    data=wire(call,body=body)
                    assert peers[sequence-1][1].write(data)==len(data)
                    peers[sequence-1][1].close()
                    data=packet('source_consumed',sequence=sequence)
                    assert node_write.write(data)==len(data)
                if successful:
                    size=int.from_bytes(_peer_exact(node_read,4,original_cut,flow_finished),'big')
                    data=_peer_exact(node_read,size,original_cut,flow_finished)
                    chunk,total=parse_chunk(data,SCOPE,count,1,0,None)
                    assert chunk==ANSWER and total==len(ANSWER)
                    size=int.from_bytes(_peer_exact(node_read,4,original_cut,flow_finished),'big')
                    observations.append(json.loads(_peer_exact(node_read,size,original_cut,flow_finished)))
            except _FixturePeerStopped:
                pass
            except BaseException as error:
                peer_errors.append(error)
                node_write.close()
        peer=threading.Thread(target=node_peer)
        peer.start()
        native_write,native_read=os.write,os.read
        native_join=SystemBrokerTurn.join
        native_exit=session.GuestSession.__exit__
        native_start=threading.Thread.start
        def joined(turn):
            release_guard.set()
            return native_join(turn)
        def written(fd,data):
            result=native_write(fd,data)
            if case=='final-guard' and fd==inputs._reader._write_fd:
                assert release_guard.wait(2),'VM return cancelled the original final reply guard'
            return result
        def read(fd,size):
            data=native_read(fd,size)
            if case=='partial-denial' and partial_phase.is_set() and fd==inputs._reader._fd:
                read_tail.extend(data)
                if read_tail.endswith(b'ab'):
                    partial_read.set()
            return data
        def reaped_child(actual):
            assert actual is child and not execution.turn._thread.is_alive()
            assert all(os.fstat(fd).st_ino>0 for fd in held)
            assert len(execution.turn.exchanges)==1
            call=execution.turn.exchange.call
            assert not call._closed and os.fstat(call._staged._body.fd).st_ino>0
            assert inputs._profile.fd>=0 and not inputs._closed
            reaped.append(actual)
            actual.returncode=-15
        def exited(owner,*args):
            result=native_exit(owner,*args)
            if owner is guest:
                raise close_error
            return result
        def start(thread):
            native_start(thread)
            if thread is execution.turn._thread:
                raise start_error
        def producer(qemu,images,work,port,**options):
            assert (qemu,images,work)==(guest._qemu,guest._images,guest._work)
            assert port==inputs.offer.guest.port and options['deadline']==original_cut
            assert options['task_input'] is guest._task_input
            assert options['cancel'] is guest._task_input
            assert parent._execution_taken and execution._running_thread==threading.get_ident()
            refuse(execution.close)
            if case in ('vm-error','vm-close-error'):
                raise producer_error
            if case=='bad-request':
                raw=b'not JSON'
                os.write(guest._fifos['inference.out'],b'RBINF1 8\n'+raw)
                assert parent.cancel.wait(1)
                raise producer_error
            for sequence in range(1,count+1):
                raw=request_frame(inputs.profile)
                os.write(guest._fifos['inference.out'],b'RBINF1 '+str(len(raw)).encode()+b'\n'+raw)
                expected=response_frame(200,b'system-reply-'+str(sequence).encode())
                assert fifo_exact(guest._fifos['inference.in'],len(expected),inputs)==expected
            if case=='capacity':
                raw=b'not JSON'
                os.write(guest._fifos['inference.out'],b'RBINF1 8\n'+raw)
                assert fifo_exact(guest._fifos['inference.in'],len(CAPACITY_RESPONSE),inputs)==CAPACITY_RESPONSE
            if case=='partial-denial':
                partial_phase.set()
                os.write(guest._fifos['inference.out'],b'RBINF1 9\nab')
                assert partial_read.wait(1)
            if case=='pending':
                raise pending
            return console(events(ANSWER.decode())),b'',report(guest)
        caught=result=None
        vm_calls=0
        try:
            with ExitStack() as patches:
                vm=patches.enter_context(patch.object(session.vm,'run',side_effect=producer))
                patches.enter_context(patch.object(SystemBrokerTurn,'join',new=joined))
                patches.enter_context(patch.object(os,'write',new=written))
                patches.enter_context(patch.object(os,'read',new=read))
                if case=='pending':
                    patches.enter_context(patch.object(runtime,'kill_and_reap',side_effect=reaped_child))
                if case=='vm-close-error':
                    patches.enter_context(patch.object(session.GuestSession,'__exit__',new=exited))
                if case=='start-refused':
                    signal.signal(signal.SIGINT,lambda *_:None)
                if case=='after-start-error':
                    patches.enter_context(patch.object(threading.Thread,'start',new=start))
                try:
                    result=execution.run()
                except BaseException as error:
                    caught=error
                finally:
                    signal.signal(signal.SIGINT,signal.default_int_handler)
                vm_calls=vm.call_count
            assert vm_calls==(0 if case in ('no-grant','start-refused','after-start-error') else 1)
            assert not execution.turn._thread.is_alive() and guest._closed
            assert inputs._deadline==original_cut and parent.deadline==original_cut
            assert not inputs._closed and os.fstat(inputs._profile.fd).st_ino>0
            for old in execution.turn.exchanges:
                assert not old.call._closed and os.fstat(old.call._staged._body.fd).st_ino>0
            if successful or case=='zero':
                assert caught is None,repr(caught)
                assert result is execution.result
                assert result.data()['provider_usage'] is None and result.data()['outer_outcome'] is None
                assert result.data()['launch_qualified'] is False
                assert len(execution.turn.exchanges)==count and len(parent._retired)==count
            else:
                assert caught is not None
                expected=pending if case=='pending' else start_error if case=='after-start-error' else producer_error
                if case not in ('no-grant','start-refused'):
                    assert group_contains(caught,expected),repr(caught)
                if case=='vm-close-error':
                    assert group_contains(caught,close_error),repr(caught)
                if case=='pending':
                    assert reaped==[child] and child.stdout.closed and child.stderr.closed
            refuse(execution.run)
            execution.close()
            assert execution.turn._closed and execution._closed
            for old in execution.turn.exchanges:
                assert old.call._closed and old._closed
            inputs.close()
            if successful:
                execution.publish_observation()
                refuse(execution.publish_observation)
            else:
                refuse(execution.publish_observation)
            flow_finished.set()
            peer.join(2)
            assert not peer.is_alive() and not peer_errors,peer_errors
            if successful:
                assert len(observations)==1
                value=observations[0]
                assert value['protocol']==3 and value['kind']=='guest_execution_observed'
                assert value['sequence']==count and value['broker_response_delivered'] is True
                assert value['provider_usage'] is None and value['outer_outcome'] is None
                assert value['launch_qualified'] is False
            else:
                assert not observations
            assert not key_opens
            return {'case':case,'exchanges':len(execution.turn.exchanges),'retired':len(parent._retired),
                    'simulated_vm_invocations':vm_calls,'pending_reaps':len(reaped),
                    'observation_frames':len(observations),'key_opens':0,'provider_calls':0,'vm_starts':0}
        finally:
            flow_finished.set()
            release_guard.set()
            peer.join(2)
            execution.close()
            child.stdout.close();child.stderr.close()


class SystemExecutionControls(unittest.TestCase):
    def test_actual_original_system_execution_and_simulated_vm_cleanup(self):
        for case in ('one','two','capacity','partial-denial','final-guard','zero','no-grant',
                     'start-refused','after-start-error','vm-error','vm-close-error','pending','bad-request'):
            with self.subTest(case=case):
                result=subprocess.run([sys.executable,'-I','-B','-S',__file__,'--case',case],
                                      cwd=ROOT,capture_output=True,timeout=20)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--case':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else:
        unittest.main()
