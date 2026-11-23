"""Bounded task startup data over actual imported pipes, no Node/VM authority."""
import copy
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
import harness_guest_task_wire as wire
import harness_private_store as store
from harness_serial_startup import SerialStartup
from probe_harness_task_input import samples
from test_harness_serial_broker_worker import roles
from task_context_fixture import context_task, encoded

SCOPE = 'original_task_scope'


def records(data):
    return [{'protocol':4,'kind':'guest_task_input','scope_id':SCOPE,'sequence':index+1,
             'offset':index*1500,'total_bytes':len(data),'data_hex':part.hex()}
            for index,part in enumerate(data[offset:offset+1500] for offset in range(0,len(data),1500))]


def frame(row):
    data = json.dumps(row,separators=(',',':')).encode()
    return len(data).to_bytes(4,'big')+data


def run_case(case):
    saved = os.dup(0)
    try:
        with roles() as (bootstrap,node_write,_,_producer,_reply,publish):
            os.dup2(bootstrap.fileno(),0,inheritable=True)
            publish()
            startup = SerialStartup.from_stdio()
            owned = [*startup.control._fds,startup._slots[0].bridge.fileno(),startup._slots[0].reply_reader._fd]
            pins = {fd:(os.fstat(fd).st_dev,os.fstat(fd).st_ino) for fd in owned}
            data = samples()['boundary' if case in ('boundary','changed-total') else 'opaque']
            if case in ('context','revision','hidden-revision'):
                value = context_task('contribute' if case == 'context' else 'revise')
                if case == 'context':
                    value['context']['events'][0]['body']['padding'] = ''
                    value['context']['events'][0]['body']['padding'] = 'x'*(32768-len(encoded(value)))
                if case == 'hidden-revision':value['context']['events'][1]['body'] = {'blind':True}
                data = encoded(value)
            rows = records(data)
            if case == 'changed-total':
                rows = rows[:2];rows[1]['total_bytes'] -= 1
            payload = b''.join(frame(row) for row in rows)
            if case == 'truncated': payload = payload[:-3]
            elif case == 'oversized': payload = (4097).to_bytes(4,'big')
            stop = threading.Event();cancel = threading.Event();errors = [];writer = None
            try:
                def write():
                    try:
                        remaining = memoryview(payload)
                        while remaining and not stop.is_set():
                            if not select.select([], [node_write], [], .05)[1]:continue
                            try: count = os.write(node_write.fileno(),remaining)
                            except BlockingIOError:continue
                            remaining = remaining[count:]
                    except BaseException as error:
                        errors.append(error)
                    finally:
                        node_write.close()

                if case not in ('expired','cancelled','after-parent'):
                    writer = threading.Thread(target=write);writer.start()
                if case == 'after-parent':startup._claim_parent()
                if case == 'cancelled':cancel.set()
                cut = startup.startup_started-1 if case == 'expired' else startup.startup_started+5
                failure = None
                read = wire._read;calls = [];read_error = OSError('controlled task startup read failure')
                def observed_read(*args):
                    if calls and case in ('cancel-between','read-error'):
                        raise AssertionError('read continued after cancellation/failure')
                    result = read(*args);calls.append(True)
                    if case == 'cancel-between':cancel.set()
                    if case == 'read-error':raise read_error
                    return result
                with patch.object(wire,'_read',new=observed_read):
                    try:
                        actual = wire.receive_task_input(startup,SCOPE,deadline=cut,cancel=cancel.is_set)
                    except (store.Refused,OSError) as error:
                        failure = error
                if case == 'read-error':assert failure is read_error
                if case in ('cancel-between','read-error'):assert len(calls)==1
                positive = case in ('opaque','boundary','legacy','context','revision')
                assert (failure is None)==positive,(case,repr(failure))
                for fd,pin in pins.items():
                    assert (os.fstat(fd).st_dev,os.fstat(fd).st_ino)==pin
                startup.check()
                # A failed input retains its claimed phase; no second read.
                try:wire.receive_task_input(startup,SCOPE,deadline=startup.startup_started+5,cancel=lambda:False)
                except store.Refused:pass
                else:raise AssertionError('task startup read retried')
                if positive:
                    assert actual==data and startup._task_input is actual
                    if case == 'legacy':
                        try:startup._claim_preparation()
                        except store.Refused as error:assert 'fixed task preparation' in str(error)
                        else:raise AssertionError('legacy task fallback accepted')
                    else:
                        assert startup._claim_parent() is startup.control
                        channel,original = startup._claim_task_preparation()
                        assert channel is startup.control and original is actual
                else:
                    assert startup._task_input is None
                    for operation in (startup._claim_task_preparation,lambda:startup.claim_slot(1)):
                        try:operation()
                        except store.Refused:pass
                        else:raise AssertionError('incomplete task prepared or borrowed')
            finally:
                stop.set()
                if writer is not None:writer.join()
                startup.finish()
            assert not errors,errors
            for fd in owned:
                try:os.fstat(fd)
                except OSError:pass
                else:raise AssertionError('known imported descriptor not consumed')
            return {'case':case,'bytes':len(data) if positive else 0,'refused':not positive,
                    'known_imports_consumed':len(owned),'writer_joined':writer is None or not writer.is_alive()}
    finally:
        os.dup2(saved,0);os.close(saved)


class TaskWireControls(unittest.TestCase):
    def test_strict_order_extent_family_and_encoding_refusals(self):
        data = samples()['opaque'];original = records(data)[0]
        body,total = wire._chunk(json.dumps(original).encode(),SCOPE,1,0,None)
        self.assertEqual((body,total),(data,len(data)))
        for key,bad in [('protocol',True),('protocol',3),('kind','execute_guest'),('scope_id','foreign'),
                        ('sequence',True),('sequence',2),('offset',1),('total_bytes',32769),
                        ('total_bytes',True),('data_hex','A0'),('data_hex','0'),('data_hex',''),
                        ('extra','selector')]:
            changed = copy.deepcopy(original);changed[key] = bad
            with self.subTest(key=key,bad=bad),self.assertRaises(store.Refused):
                wire._chunk(json.dumps(changed).encode(),SCOPE,1,0,None)
        duplicate = b'{"protocol":4,'+json.dumps(original).encode()[1:]
        for payload in (duplicate,b'x'*4097,b'NaN',b'[]'):
            with self.assertRaises(store.Refused):wire._chunk(payload,SCOPE,1,0,None)

    def test_original_bootstrap_pipe_receive_and_refusal_custody(self):
        for case in ('opaque','boundary','truncated','oversized','changed-total','expired',
                     'cancelled','cancel-between','read-error','after-parent','legacy',
                     'context','revision','hidden-revision'):
            with self.subTest(case=case):
                result = subprocess.run([sys.executable,'-I','-B','-S',__file__,'--case',case],
                                        cwd=ROOT,capture_output=True,timeout=10)
                self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
                report = json.loads(result.stdout)
                self.assertEqual(report['known_imports_consumed'],4)
                self.assertTrue(report['writer_joined'])
                print(result.stdout.decode().strip())


if __name__ == '__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--case':
        print(json.dumps(run_case(sys.argv[2]),sort_keys=True))
    else:unittest.main()
