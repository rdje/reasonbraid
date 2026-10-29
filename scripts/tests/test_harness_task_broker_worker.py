"""Fixed task preparation over actual startup pipes; runtime simulated, no grant."""
import copy
import hashlib
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import threading
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
import harness_serial_broker_worker as worker
import harness_guest_task_wire as wire
import harness_guest_vm as vm
from harness_control_reader import finish_before_exit
from harness_guest_broker_inputs import GuestBrokerInputs
import harness_private_store as store
from harness_serial_startup import SerialStartup
from probe_harness_task_input import samples
from test_harness_guest_broker import offer
from test_harness_guest_broker_inputs import sources
from test_harness_guest_task_wire import records,frame
from test_harness_serial_broker_worker import roles,exact

SMALL_PIN = (10,hashlib.sha256(b'compressed').hexdigest())


def causes(error):
    if isinstance(error,BaseExceptionGroup):
        return [leaf for child in error.exceptions for leaf in causes(child)]
    return [error]


def flow_case(case):
    saved = os.dup(0);startup = None
    try:
        with roles() as (bootstrap,node_write,node_read,_producer,_reply,publish), \
                sources() as (value,_,_profile,attempts):
            os.dup2(bootstrap.fileno(),0,inheritable=True);publish()
            startup = SerialStartup.from_stdio()
            held = [*startup.control._fds,startup._slots[0].bridge.fileno(),startup._slots[0].reply_reader._fd]
            pins = {fd:(os.fstat(fd).st_dev,os.fstat(fd).st_ino) for fd in held}
            value.update(protocol=4,kind='prepare_guest_task_broker',lifetime_ms=5000)
            value['provider']['lifetime_ms'] = 5000
            if case=='legacy-offer':value.update(protocol=3,kind='prepare_guest_serial_broker')
            data = b'{}' if case=='malformed' else samples()['boundary' if case=='boundary' else 'opaque']
            chunks = records(data)
            for chunk in chunks:chunk['scope_id'] = value['scope_id']
            payload = frame(value)+b''.join(frame(row) for row in chunks)
            positive = case in ('valid','boundary')
            stop = threading.Event();errors = [];notices = [];prepared = []
            def parent():
                try:
                    remaining = memoryview(payload)
                    while remaining and not stop.is_set():
                        if not select.select([], [node_write], [], .05)[1]:continue
                        try:count = os.write(node_write.fileno(),remaining)
                        except BlockingIOError:continue
                        remaining = remaining[count:]
                    cut = startup.startup_started+5
                    if positive:
                        size = int.from_bytes(exact(node_read,4,cut),'big')
                        notices.append(json.loads(exact(node_read,size,cut)))
                    else:
                        assert select.select([node_read], [], [], max(0,cut-time.monotonic()))[0]
                        assert node_read.read(4)==b'', 'unexpected task Ready'
                except BaseException as error:errors.append(error)
                finally:node_write.close()

            original_factory = GuestBrokerInputs.from_task_startup
            def prepare(payload,startup,*,deadline,cancel):
                if case=='scope':
                    changed = json.loads(payload);changed['scope_id']='changed-scope';payload=json.dumps(changed).encode()
                owner = original_factory(payload,startup,deadline=deadline,cancel=cancel)
                task = owner.guest._task_input
                prepared.append((task,task._held.fd))
                assert task.data is startup._task_input and owner.offer.guest.scope_id==startup._task_input_scope
                assert task.deadline==deadline and owner.guest._images.task_input_required
                assert owner.guest._work.read_file('task-input.json')==data
                return owner

            controller = threading.Thread(target=parent);controller.start()
            try:
                chosen = vm.TASK_INITRAMFS_PIN if case=='wrong-image' else SMALL_PIN
                with patch.object(vm,'TASK_INITRAMFS_PIN',chosen),patch.object(
                        GuestBrokerInputs,'from_task_startup',side_effect=prepare):
                    failure = None
                    try:result = worker.run_execution(startup,require_task_input=True)
                    except BaseException as error:failure=error
                if failure is not None:finish_before_exit(failure)
                assert (failure is None)==positive,(case,repr(failure))
                if not positive:assert isinstance(causes(failure)[0],store.Refused),repr(failure)
                if case=='scope':assert 'original received task scope' in str(causes(failure)[0])
                if positive:
                    assert result=='parent_closed'
                    assert notices==[{'protocol':4,'kind':'guest_task_broker_ready','scope_id':value['scope_id']}]
                    assert len(prepared)==1
                else:
                    assert not notices and not prepared
                    if case in ('malformed','legacy-offer','scope'):assert os.listdir(attempts.fd)==[]
            finally:
                stop.set();controller.join()
            assert not errors,errors
            assert startup._claimed==[False]
            for task,fd in prepared:
                assert task._closed
                try:os.fstat(fd)
                except OSError:pass
                else:raise AssertionError('task input survived input cleanup')
            # The shared flow has joined its reader and finished control; slots
            # remain borrowed from the outer startup until its explicit finish.
            for fd in held[2:]:
                assert (os.fstat(fd).st_dev,os.fstat(fd).st_ino)==pins[fd]
            startup.finish()
            for fd in held:
                try:os.fstat(fd)
                except OSError:pass
                else:raise AssertionError('known startup import survived joined finish')
            return {'case':case,'ready':positive,'bytes':len(data) if positive else 0,
                    'slots_claimed':0,'vm_provider_started':False,'controller_joined':not controller.is_alive()}
    finally:
        if startup is not None:startup.finish()
        os.dup2(saved,0);os.close(saved)


class TaskWorkerControls(unittest.TestCase):
    def test_closed_preparation_and_distinct_readiness_family(self):
        value=offer();value.update(protocol=4,kind='prepare_guest_task_broker')
        parsed=wire.parse_offer(json.dumps(value).encode())
        self.assertEqual(parsed.guest.scope_id,value['scope_id'])
        for field,bad in [('protocol',True),('protocol',3),('kind','prepare_guest_serial_broker'),
                          ('task',{}),('command','foreign')]:
            changed=copy.deepcopy(value);changed[field]=bad
            with self.assertRaises(store.Refused):wire.parse_offer(json.dumps(changed).encode())
        ready=wire.ready_frame(value['scope_id'])
        self.assertEqual(int.from_bytes(ready[:4],'big'),len(ready)-4)
        self.assertEqual(json.loads(ready[4:]),{'protocol':4,'kind':'guest_task_broker_ready','scope_id':value['scope_id']})

    def test_actual_task_preparation_before_ready_without_execution_grant(self):
        for case in ('valid','boundary','wrong-image','malformed','legacy-offer','scope'):
            with self.subTest(case=case):
                result=subprocess.run([sys.executable,'-I','-B','-S',__file__,'--case',case],
                                      cwd=ROOT,capture_output=True,timeout=12)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                print(result.stdout.decode().strip())

    def test_fixed_task_entrypoint_rejects_flags_arguments_and_wrong_stdio(self):
        script=ROOT/'scripts/harness_task_broker_worker.py'
        for flags,args,expected in ((['-B'],[],2),(['-I','-B','-S'],['foreign'],2),(['-I','-B','-S'],[],1)):
            result=subprocess.run([sys.executable,*flags,str(script),*args],cwd=ROOT,
                                  input=b'not bootstrap',capture_output=True,timeout=5)
            self.assertEqual(result.returncode,expected,(result.stdout,result.stderr))
            self.assertEqual((result.stdout,result.stderr),(b'',b''))


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--case':print(json.dumps(flow_case(sys.argv[2]),sort_keys=True))
    else:unittest.main()
