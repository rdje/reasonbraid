"""Actual original typed parent bindings, controlled peers; no Node/VM/provider.

Subjects: harness_serial_parent.py, harness_serial_startup.py, harness_serial_control.py.
"""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
from harness_control_reader import ReaderCleanupPending, finish_before_exit
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_broker_call import GuestBrokerCall
import harness_private_store as store
from harness_serial_parent import SerialGuestParent
import harness_serial_parent as parent_module
from test_harness_guest_broker_call import configure, send
from test_harness_guest_broker_inputs import sources
from test_harness_provider_credentials import frame
from test_harness_serial_call_routes import original_slots, assert_refused
from test_harness_serial_broker_worker import exact


def message(kind, **fields):
    payload=json.dumps({'protocol':3,'kind':kind,'scope_id':'original-scope',**fields},
                       separators=(',',':')).encode()
    return len(payload).to_bytes(4,'big')+payload


def run_case(case):
    with original_slots(control=True) as (startup,_,node_write,node_read), sources() as (value,_,_,_):
        configure(value)
        value.update(protocol=3,kind='prepare_guest_serial_broker')
        deadline=startup.startup_started+12
        parent=SerialGuestParent(startup,deadline=deadline)
        try:
            assert parent.channel is startup.control and parent.next_sequence==1
            for operation in (lambda:SerialGuestParent(startup,deadline=deadline),
                              lambda:copy.copy(parent),lambda:setattr(parent,'_next_sequence',2)):
                try: operation()
                except (store.Refused,TypeError,AttributeError): pass
                else: raise AssertionError('parent ownership recreated or mutated')
            assert not parent.cancel.is_set()
            callback=threading.Event().is_set if case=='foreign-event' else parent.cancel.is_set
            with GuestBrokerInputs.from_serial_startup(json.dumps(value).encode(),startup,
                    deadline=deadline,cancel=callback) as inputs:
                if case=='foreign-event':
                    assert_refused(lambda:parent.arm_execution(inputs))
                    assert parent.cancel.is_set() and parent.reason=='invalid_execution_state'
                    assert parent._execution_inputs is None and startup._claimed==[False,False]
                    return {'case':case,'refused':True,'advanced':False}
                if case=='unarmed':
                    node_write.write(message('execute_guest'))
                    assert parent.cancel.wait(2) and parent.reason=='unexpected_input'
                    assert_refused(lambda:parent.arm_execution(inputs))
                    return {'case':case,'refused':True,'advanced':False}
                parent.arm_execution(inputs)
                node_write.write(message('execute_guest'))
                assert parent.execution_available.wait(2)
                assert not parent.cancel.is_set()
                parent.take_execution(inputs)
                assert parent._execution_taken and parent._execution_inputs is inputs
                send(inputs,frame(inputs.profile))
                with GuestBrokerCall(inputs,1) as call:
                    parent.arm_notice(call)
                    if case=='unpublished':
                        node_write.write(message('source_consumed',sequence=1))
                        assert parent.cancel.wait(2) and parent.reason=='unexpected_input'
                        assert call.response_delivery is None and parent._consumed is None
                        return {'case':case,'refused':True,'advanced':False}
                    call.publish()
                    cut=time.monotonic()+2
                    size=int.from_bytes(exact(node_read,4,cut),'big')
                    proposal=json.loads(exact(node_read,size,cut))
                    assert proposal['protocol']==3 and proposal['sequence']==1
                    held=[startup.control.fileno(),call._reply_reader._fd,call._staged._body.fd]
                    pins={fd:(os.fstat(fd).st_dev,os.fstat(fd).st_ino) for fd in held}
                    def held_originals():
                        assert all((os.fstat(fd).st_dev,os.fstat(fd).st_ino)==pin for fd,pin in pins.items())
                    if case=='partial':
                        received=threading.Event()
                        cuts=[]
                        native_receive=parent._reader.receive
                        def receive(*args,**kwargs):
                            data=native_receive(*args,**kwargs)
                            if data:
                                cuts.append(kwargs['deadline'])
                                received.set()
                            return data
                        with patch.object(parent._reader,'receive',side_effect=receive):
                            node_write.write(b'\x00\x00')
                            assert received.wait(2) and cuts[0]<parent.deadline
                            with patch.object(parent_module.time,'monotonic',return_value=cuts[0]+.001):
                                assert parent.cancel.wait(2) and parent.reason=='serial_frame_deadline'
                        assert parent._consumed is None and parent.next_sequence==1
                        held_originals()
                        return {'case':case,'refused':True,'advanced':False,'controlled_partial_cut':True}
                    if case in ('notice','legacy','foreign','foreign-scope','duplicate','pending','early','eof'):
                        data=message('guest_call_notice',sequence=1,disposition='unknown') if case=='notice' else \
                             message('source_consumed',sequence=2 if case=='foreign' else 1)
                        if case=='legacy':
                            data=message('source_consumed',sequence=1,protocol=2)
                        elif case=='foreign-scope':
                            data=message('source_consumed',sequence=1,scope_id='foreign')
                        assert node_write.write(data)==len(data)
                    if case=='notice':
                        assert parent.available.wait(2) and parent.cancel.is_set()
                        assert parent.take_notice(call).disposition=='unknown'
                        assert_refused(lambda:parent.take_notice(call))
                        assert parent._consumed is None
                    elif case in ('legacy','foreign','foreign-scope'):
                        assert parent.cancel.wait(2) and parent.reason=='invalid_serial_message'
                        assert parent.protocol_error is not None and parent._consumed is None
                    else:
                        assert parent.source_consumed_available.wait(2)
                        consumed=parent.source_consumed_for(call)
                        assert consumed.scope_id==value['scope_id'] and consumed.sequence==1
                        assert parent._call is call and not parent.cancel.is_set()
                        assert not parent.available.is_set() and call.response_delivery is None
                        assert parent.next_sequence==1 and startup._claimed==[True,False]
                        assert_refused(lambda:parent.source_consumed_for(object()))
                        if case=='duplicate':
                            node_write.write(message('source_consumed',sequence=1))
                            assert parent.cancel.wait(2) and parent.reason=='invalid_serial_message'
                            assert parent.source_consumed_for(call) is consumed
                        elif case=='eof':
                            node_write.close()
                            assert parent.cancel.wait(2) and parent.reason=='parent_closed'
                            assert parent.source_consumed_for(call) is consumed
                        elif case=='pending':
                            native_join=parent._reader.thread.join
                            interrupted=InterruptedError('controlled original serial join')
                            def join():
                                held_originals()
                                raise interrupted
                            with patch.object(parent._reader.thread,'join',side_effect=join):
                                try: parent.close()
                                except ReaderCleanupPending as error:
                                    pending=error
                                    assert not parent.reader_closed
                                    held_originals()
                                else: raise AssertionError('unconfirmed serial join released')
                            finish_before_exit(pending)
                            assert parent.reader_closed and interrupted in parent.errors
                            assert parent._reader.thread.join==native_join
                    held_originals()
                    assert parent.next_sequence==1
                    assert call.response_delivery is None and not call._input_export_attempted
                    return {'case':case,'consumed':parent._consumed is not None,
                            'notice':parent._notice is not None,'advanced':False,
                            'originals_held':True,'pending_join_consumed':case=='pending'}
        finally:
            # Join consumes pending cleanup only; no parent/reset or resource release.
            try: parent.close()
            except ReaderCleanupPending as error: finish_before_exit(error)
            except InterruptedError:
                assert case=='pending' and parent.reader_closed
            assert parent.reader_closed


class SerialParentControls(unittest.TestCase):
    def test_actual_original_reader_bindings_and_early_data_never_advance(self):
        for case in ('early','notice','foreign','foreign-scope','legacy','duplicate','eof',
                     'unarmed','unpublished','foreign-event','partial','pending'):
            with self.subTest(case=case):
                result=subprocess.run([sys.executable,'-I','-B','-S',__file__,'--child',case],
                                      cwd=ROOT,capture_output=True,timeout=15)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else: unittest.main()
