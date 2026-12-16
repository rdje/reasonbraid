"""Actual original Call/private pipe/FIFO transport; no VM/Node/provider proof."""
import copy
import errno
import gc
import hashlib
import io
import json
import os
from pathlib import Path
import pickle
import select
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
from harness_guest_input_capsule import GuestInputReceiver
import harness_mailbox_producer_response as module
from harness_mailbox_producer_call import MailboxProducerCallPending
from harness_mailbox_startup import MailboxStartupCleanupPending
import harness_mailbox_source_messages as wire
from harness_mailbox_system_input_match import match_system_inputs
import harness_private_store as store
from harness_system_input_capsule import SystemInputReceiver
from test_harness_mailbox_producer_call import run_call
from test_harness_serial_startup import live
from probe_harness_prepared_guest import _ThreadCustody,_finish_threads


def run_response(case):
    scenario=case
    system=case.startswith('system-')
    case=case.removeprefix('system-')

    def inspect(startup,call,peer,writer):
        source=startup.retained_profile_sources();state=source._state
        receiver_type=SystemInputReceiver if system else GuestInputReceiver
        receiver=receiver_type(peer,deadline=startup.deadline);capsule=None
        source_thread=guest_thread=operation=None
        stop=threading.Event();release=threading.Event();entered=threading.Event()
        errors=[];failures=[];results=[];reads=[];writes=[];guest_bytes=bytearray();pending=[]
        native_read,native_write=os.read,os.write
        original_clock=time.monotonic
        baseline={fd:pin for fd,pin in live().items() if fd!=writer.fileno()};guest_handle=None
        error=OSError(errno.EIO,'controlled original mailbox FIFO write failure')
        try:
            if case!='missing-export':
                call.export_inputs();capsule=receiver.receive()
                assert len(capsule._fds)==(7 if system else 8) and call.retained_input_export().published
                if system:
                    staged=call._staged
                    assert json.loads(staged._frame)['body']['model']=='reasonbraid-probe-model'
                    assert json.loads(staged.canonical_data)['model']==state.provider.settings.model=='operator-model'
                    assert staged._certificate is state.certificate is None
                    assert not (ROOT/staged.work_relative/'certificate.pem').exists()
                    assert not (ROOT/state.provider.settings.credential_path).exists()
                    match_system_inputs(capsule,profile=state.provider,work=staged._work,body=staged._body,
                                        request=call._request,call=call.data)
            assert call.retained_response() is None and call.response_delivery is None
            for bad in (lambda:call.receive_response(writer),lambda:call.deliver_response(b'caller body'),
                        module.MailboxProducerReply,module.MailboxProducerDelivery):
                with unittest.TestCase().assertRaises(TypeError):bad()
            assert not call._response_attempted and not call._delivery_attempted
            body=(bytes(range(256))*(wire.MAX_RESPONSE_BYTES//256) if case=='maximum' else b'original\x00private\xffreply')
            value={'protocol':5,'kind':wire.RESPONSE,'call':json.loads(call.offer_frame()[4:]),
                   'response_bytes':len(body),'response_sha256':hashlib.sha256(body).hexdigest()}
            if case=='foreign-call':value['call']['request_sha256']='f'*64
            if case=='wrong-digest':value['response_sha256']='0'*64
            prefix=wire.response_frame(value)
            data=prefix+body
            if case=='truncated':data=data[:-1]
            if case=='extra':data+=b'x'
            if case=='oversize-metadata':data=(wire.MAX_FRAME_BYTES+1).to_bytes(4,'big')
            if case=='missing-export':writer.close()
            else:
                def send_source():
                    try:
                        remaining=memoryview(data)
                        while remaining and not stop.is_set():
                            assert original_clock()<startup.deadline
                            if not select.select([],[writer],[],.02)[1]:continue
                            try:count=native_write(writer.fileno(),remaining[:65536])
                            except (BlockingIOError,InterruptedError):continue
                            assert count>0;remaining=remaining[count:]
                        if not stop.is_set():assert not remaining
                        if case=='retained-writer':
                            entered.set();assert release.wait(3)
                    except BrokenPipeError:
                        assert case in ('foreign-call','oversize-metadata','close-read')
                    except BaseException as actual:errors.append(actual)
                    finally:writer.close()
                source_thread=_ThreadCustody(target=send_source,args=());source_thread.start()
            held=baseline
            def check_held():
                assert not state.finished and not call._finished and not state.vm._closed
                for fd,pin in held.items():
                    row=os.fstat(fd);assert (row.st_dev,row.st_ino)==pin[:2]
            def receive():
                try:results.append(call.receive_response())
                except BaseException as actual:failures.append(actual)
            reader_fd=call._reply_reader._fd
            def reading(fd,size):
                if fd==reader_fd:
                    reads.append(size)
                    if case=='fragmented' and len(reads)==1:raise BlockingIOError()
                    if case=='fragmented' and len(reads)==2:raise InterruptedError()
                    if case=='fragmented':size=min(size,7)
                return native_read(fd,size)
            selector_type=module.selectors.DefaultSelector
            class PausedRead(selector_type):
                def select(self,timeout=None):
                    entered.set();assert release.wait(3)
                    return super().select(0)
            replaced=[]
            class ReplaceAfterWait(selector_type):
                def select(self,timeout=None):
                    ready=super().select(timeout)
                    if ready and not replaced:
                        path=ROOT/call.data.work
                        (path/'request.json').rename(path/'original-request.json')
                        (path/'request.json').write_bytes(call._staged.canonical_data)
                        (path/'request.json').chmod(0o600);replaced.append(True)
                    return ready
            with patch.object(module.os,'read',side_effect=reading):
                if case=='close-read':
                    with patch.object(module.selectors,'DefaultSelector',PausedRead):
                        operation=_ThreadCustody(target=receive,args=());operation.start()
                        assert entered.wait(2)
                        with unittest.TestCase().assertRaises(store.Refused):call.receive_response()
                        assert not state.stop.is_set(),'duplicate receipt stopped original I/O'
                        try:source.close()
                        except MailboxProducerCallPending as actual:pending.append(actual)
                        else:raise AssertionError('active original receipt lost outer scopes')
                        check_held()
                        assert pending[0].owner is call and pending[0].startup is startup
                        with unittest.TestCase().assertRaises(MailboxStartupCleanupPending):startup.finish()
                        with unittest.TestCase().assertRaises(MailboxProducerCallPending):pending[0].finish_cleanup()
                        release.set();_finish_threads(operation)
                elif case=='retained-writer':
                    operation=_ThreadCustody(target=receive,args=());operation.start()
                    assert entered.wait(2)
                    # The actual source writer remains open after all body bytes.
                    limit=original_clock()+2
                    while original_clock()<limit and not call._response_cut:time.sleep(.005)
                    assert call._response_cut is not None
                    time.sleep(.04)
                    assert call.retained_response() is None and not results and not failures
                    release.set();_finish_threads(operation)
                elif case=='replace-after-wait':
                    with patch.object(module.selectors,'DefaultSelector',ReplaceAfterWait):receive()
                else:receive()
            if failures:stop.set()  # Stop our independent writer after actual receipt refusal.
            if source_thread is not None:_finish_threads(source_thread)
            assert not errors,(errors,failures)
            negative=case in ('missing-export','foreign-call','wrong-digest','truncated','extra',
                             'oversize-metadata','close-read','replace-after-wait')
            if negative:
                assert not results and len(failures)==1,failures
                assert isinstance(failures[0],store.Refused),failures
                assert call.private_causes[0] is source.private_causes[0] is failures[0]
                assert call.retained_response() is None and not call._response_active
                assert call.response_delivery is None and state.finished
                if case=='missing-export':assert not reads and not call._reply_reader._receipt_attempted
                if case=='replace-after-wait':assert replaced and not reads
                first=call.private_causes
                with unittest.TestCase().assertRaises(store.Refused):call.receive_response()
                assert call.private_causes==first
                for actual in pending:actual.finish_cleanup()
                return {'case':case,'received':False,'delivered':False,'response_bytes':0}
            assert not failures and len(results)==1,failures
            reply=results.pop();assert type(reply) is module.MailboxProducerReply
            with unittest.TestCase().assertRaises(store.Refused):call.receive_response()
            assert not state.stop.is_set()
            original_cut=call._response_cut
            assert original_cut is not None and original_cut<startup.deadline
            output_fd=state.vm._fifos[0][1]
            # Native independent guest-side interface remains inspectable even
            # after the product refuses and retires its own actual file guards.
            guest_handle=io.FileIO('/dev/fd/'+str(output_fd),'r')
            os.set_inheritable(guest_handle.fileno(),False);os.set_blocking(guest_handle.fileno(),False)
            filler=b''
            if case=='backpressure-cut':
                while True:
                    try:
                        count=native_write(output_fd,b'f'*65536);filler+=b'f'*count
                    except BlockingIOError:break
                assert filler
            elif case not in ('expired-cut','replace-fifo','close-write'):
                def read_guest():
                    try:
                        while True:
                            if select.select([guest_handle],[],[],.02)[0]:
                                part=native_read(guest_handle.fileno(),65536)
                                if part:guest_bytes.extend(part);continue
                            if stop.is_set():break
                    except BaseException as actual:errors.append(actual)
                guest_thread=_ThreadCustody(target=read_guest,args=());guest_thread.start()
            if case=='replace-fifo':
                os.rename('inference.in','old.in',src_dir_fd=state.work.fd,dst_dir_fd=state.work.fd)
                os.mkfifo('inference.in',0o600,dir_fd=state.work.fd)
            def writing(fd,part):
                if fd==output_fd:
                    writes.append(len(part))
                    if case=='fragmented' and len(writes)==1:raise BlockingIOError()
                    if case=='fragmented' and len(writes)==2:raise InterruptedError()
                    if case=='partial-fault' and len(writes)>1:raise error
                    count=native_write(fd,part[:7] if case in ('fragmented','partial-fault') else part)
                    if case=='cancel-after-write':startup.close()
                    return count
                return native_write(fd,part)
            clock=[None]
            class FullFifo(selector_type):
                def select(self,timeout=None):
                    ready=super().select(0)
                    assert not ready,'FIFO was not actually backpressured'
                    clock[0]=original_cut+.01
                    return []
            def now():return original_clock() if clock[0] is None else clock[0]
            def deliver():
                try:results.append(call.deliver_response())
                except BaseException as actual:failures.append(actual)
            with patch.object(module.os,'write',side_effect=writing):
                if case=='expired-cut':
                    assert original_cut+.01<startup.deadline
                    with patch.object(module.time,'monotonic',return_value=original_cut+.01):deliver()
                elif case=='backpressure-cut':
                    with patch.object(module.selectors,'DefaultSelector',FullFifo), \
                            patch.object(module.time,'monotonic',side_effect=now):deliver()
                elif case=='close-write':
                    entered.clear();release.clear()
                    with patch.object(module.selectors,'DefaultSelector',PausedRead):
                        operation=_ThreadCustody(target=deliver,args=());operation.start()
                        assert entered.wait(2)
                        with unittest.TestCase().assertRaises(store.Refused):call.deliver_response()
                        assert not state.stop.is_set()
                        try:source.close()
                        except MailboxProducerCallPending as actual:pending.append(actual)
                        else:raise AssertionError('active FIFO write lost original scopes')
                        check_held();release.set();_finish_threads(operation)
                else:deliver()
            stop.set()
            if guest_thread is not None:_finish_threads(guest_thread)
            assert not errors,(errors,failures)
            if filler:
                while select.select([guest_handle], [], [], 0)[0]:
                    part = native_read(guest_handle.fileno(), 65536)
                    if not part:
                        break
                    guest_bytes.extend(part)
                assert bytes(guest_bytes)==filler
            assert call._response_cut==original_cut and not call._delivery_active
            failed_write=case in ('partial-fault','cancel-after-write','expired-cut','replace-fifo',
                                 'backpressure-cut','close-write')
            if failed_write:
                assert not results and len(failures)==1,failures
                assert call.response_delivery is None and state.finished
                assert call.private_causes[0] is source.private_causes[0] is failures[0]
                if case=='partial-fault':assert failures[0] is error and bytes(guest_bytes)==module.response_frame(200,body)[:7]
                else:assert isinstance(failures[0],store.Refused),failures
                if case=='cancel-after-write':assert bytes(guest_bytes)==module.response_frame(200,body)
                if case in ('expired-cut','backpressure-cut','replace-fifo','close-write'):assert not writes
                for actual in pending:actual.finish_cleanup()
            else:
                assert not failures and len(results)==1,failures
                delivery=results[0];assert type(delivery) is module.MailboxProducerDelivery
                assert call.response_delivery is delivery
                delivery.require_original(call,reply)
                for args in ((object(),reply),(call,body)):
                    with unittest.TestCase().assertRaises(store.Refused):delivery.require_original(*args)
                assert bytes(guest_bytes)==module.response_frame(200,body)
                if case=='fragmented':assert len(reads)>3 and len(writes)>3
                for copier in (copy.copy,copy.deepcopy,pickle.dumps):
                    with unittest.TestCase().assertRaises(TypeError):copier(delivery)
                source.close();delivery.require_original(call,reply)
            first=call.private_causes
            with unittest.TestCase().assertRaises(store.Refused):call.deliver_response()
            assert call.private_causes==first and call.retained_response() is reply
            # Inspect retained response data after the deadline-bound delivery.
            assert reply.metadata_data.call == call.data
            assert reply.metadata_data.response_bytes == len(body)
            with unittest.TestCase().assertRaises(store.Refused):
                reply.body_for(copy.copy(call.data))
            with unittest.TestCase().assertRaises(store.Refused):
                reply.body_for(object())
            for copier in (copy.copy, copy.deepcopy, pickle.dumps):
                with unittest.TestCase().assertRaises(TypeError):
                    copier(reply)
            del reply
            gc.collect()
            assert call.retained_response().body_for(call) == body
            return {'case':scenario,'received':True,'delivered':not failed_write,'response_bytes':len(body)}
        finally:
            stop.set();release.set()
            if state is not None and operation is not None and not operation.joined:state.stop.set()
            for task in (operation,source_thread,guest_thread):
                if task is not None:_finish_threads(task)
            if guest_handle is not None:guest_handle.close()
            if capsule is not None:capsule.close()
            writer.close()
    return run_call('normal',inspect_source=inspect,startup_lifetime_ms=15000,closes_reply_writer=True,system=system)


class MailboxProducerResponseControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-reply-python-lookup-') as lookup:
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=25)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr));self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout);self.assertEqual(record['leftovers'],0)
        self.assertTrue(record['all_threads_joined']);self.assertFalse(record['node_admission'])
        self.assertEqual(record['export']['case'],case)
        print(result.stdout.decode().strip())
    def test_exact_full_two_mib_reply_and_guest_frame_retained_after_close(self):self.child('maximum')
    def test_native_fragmentation_and_preprogress_interruptions(self):self.child('fragmented')
    def test_system_call_stages_selected_model_exports_original_leases_and_delivers_reply(self):
        self.child('system-fragmented')
    def test_actual_export_required_before_reading_private_pipe(self):self.child('missing-export')
    def test_foreign_full_call_labels_refuse(self):self.child('foreign-call')
    def test_complete_body_digest_must_match(self):self.child('wrong-digest')
    def test_partial_body_does_not_publish_reply(self):self.child('truncated')
    def test_extra_pipe_bytes_refuse(self):self.child('extra')
    def test_oversized_metadata_refuses_before_body(self):self.child('oversize-metadata')
    def test_original_writer_must_close_before_receipt(self):self.child('retained-writer')
    def test_active_private_read_preserves_outer_scope_on_close(self):self.child('close-read')
    def test_active_guest_write_preserves_outer_scope_on_close(self):self.child('close-write')
    def test_partial_native_write_failure_keeps_exact_first_cause(self):self.child('partial-fault')
    def test_full_guest_bytes_before_cancel_do_not_publish_delivery(self):self.child('cancel-after-write')
    def test_guest_delivery_reuses_first_byte_cut(self):self.child('expired-cut')
    def test_actual_backpressure_does_not_renew_first_byte_cut(self):self.child('backpressure-cut')
    def test_equal_role_replaced_fifo_refuses_before_write(self):self.child('replace-fifo')
    def test_equal_byte_request_replacement_after_wait_refuses_before_read(self):self.child('replace-after-wait')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child':print(json.dumps(run_response(sys.argv[2]),sort_keys=True))
    else:unittest.main()
